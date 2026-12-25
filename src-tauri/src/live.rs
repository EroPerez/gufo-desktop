//! Audio both ways over gufo's WebSockets: the microphone transcribed while
//! it records, and speech played while it is generated.

use std::future::Future;
use std::time::Duration;

use base64::prelude::{BASE64_STANDARD, Engine};
use futures_util::{SinkExt, StreamExt};
use reqwest_websocket::{Message, WebSocket};
use serde::Serialize;
use serde_json::{Map, Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::audio::{self, Player};
use crate::gufo::Server;

/// How long the last words may take after the microphone stops.
const LAST_WORDS: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LiveEvent {
    /// The microphone is open and the server ready.
    Listening,
    /// More text of an utterance.
    Delta { item: String, text: String },
    /// The whole text of an utterance, which replaces its deltas.
    Text { item: String, text: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SpeechEvent {
    /// Sound has started.
    Playing,
    /// Not all of it was heard; the file is whole.
    Interrupted { message: String },
}

async fn send(socket: &mut WebSocket, event: Value) -> Result<(), String> {
    socket
        .send(Message::Text(event.to_string()))
        .await
        .map_err(|e| format!("Se cortó la conexión en vivo: {e}"))
}

/// The next JSON or audio message; an error once the server closes.
async fn receive(socket: &mut WebSocket) -> Result<Message, String> {
    loop {
        match socket.next().await {
            Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => return Ok(message),
            Some(Ok(Message::Close { .. })) | None => {
                return Err("El servidor cerró la conexión en vivo".into());
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(format!("Se cortó la conexión en vivo: {e}")),
        }
    }
}

fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("Respuesta ilegible del servidor: {e}"))
}

/// The message of an `error` event, in either of the two shapes gufo uses.
fn error_of(event: &Value) -> String {
    event["error"]["message"]
        .as_str()
        .or_else(|| event["message"].as_str())
        .unwrap_or("Error del servidor")
        .into()
}

/// What a transcription event means for the page.
fn transcript(event: &Value) -> Result<Option<LiveEvent>, String> {
    let text = |key: &str| event[key].as_str().unwrap_or_default().to_string();
    let item = text("item_id");
    Ok(match event["type"].as_str().unwrap_or_default() {
        "conversation.item.input_audio_transcription.delta" => Some(LiveEvent::Delta {
            item,
            text: text("delta"),
        }),
        "conversation.item.input_audio_transcription.completed" => Some(LiveEvent::Text {
            item,
            text: text("transcript"),
        }),
        "conversation.item.input_audio_transcription.failed" => return Err(error_of(event)),
        _ => None,
    })
}

/// A commit of less than 100 ms is refused: after stopping, that only means
/// nothing was left to transcribe.
fn nothing_left(message: &str) -> bool {
    message.contains("at least 100 ms") || message.contains("buffer is empty")
}

async fn open_session(server: &Server, language: &str) -> Result<WebSocket, String> {
    let mut socket = server.socket("/v1/realtime?intent=transcription").await?;
    let mut transcription = Map::new();
    if !language.is_empty() {
        transcription.insert("language".into(), language.into());
    }
    let session = json!({
        "type": "transcription",
        "audio": { "input": {
            "transcription": transcription,
            "turn_detection": { "type": "server_vad" },
        } },
    });
    send(
        &mut socket,
        json!({ "type": "session.update", "session": session }),
    )
    .await?;
    Ok(socket)
}

/// Transcribes the microphone as it records, the server splitting it where the
/// voice pauses. `record` opens it once the server is ready. It is closed as
/// soon as `stop` resolves, however busy the connection is, which ends the audio.
pub async fn transcribe<M>(
    server: &Server,
    language: &str,
    record: impl FnOnce() -> Result<(M, UnboundedReceiver<Vec<u8>>), String>,
    stop: impl Future,
    mut emit: impl FnMut(LiveEvent),
) -> Result<(), String> {
    let mut stop = std::pin::pin!(stop);
    let mut socket = tokio::select! {
        socket = open_session(server, language) => socket?,
        _ = &mut stop => return Ok(()),
    };
    let (microphone, mut audio) = record()?;
    emit(LiveEvent::Listening);

    let session = async {
        let mut stopping = false;
        // The server also clears the buffer of a turn that was only noise.
        let mut after_speech = false;
        loop {
            tokio::select! {
                chunk = audio.recv(), if !stopping => match chunk {
                    Some(chunk) => {
                        let audio = BASE64_STANDARD.encode(chunk);
                        send(&mut socket, json!({ "type": "input_audio_buffer.append", "audio": audio })).await?;
                    }
                    // Commit what is left; `cleared` comes back once that is done.
                    None => {
                        stopping = true;
                        send(&mut socket, json!({ "type": "input_audio_buffer.commit" })).await?;
                        send(&mut socket, json!({ "type": "input_audio_buffer.clear" })).await?;
                    }
                },
                message = receive(&mut socket) => {
                    let Message::Text(text) = message? else { continue };
                    let event = parse(&text)?;
                    match event["type"].as_str().unwrap_or_default() {
                        "error" if !(stopping && nothing_left(&error_of(&event))) => {
                            return Err(error_of(&event));
                        }
                        "input_audio_buffer.cleared" if stopping && !after_speech => return Ok(()),
                        kind => after_speech = kind == "input_audio_buffer.speech_stopped",
                    }
                    if let Some(event) = transcript(&event)? {
                        emit(event);
                    }
                }
            }
        }
    };
    let release = async {
        stop.await;
        drop(microphone);
        tokio::time::sleep(LAST_WORDS).await;
    };
    tokio::select! {
        result = session => result,
        () = release => Err("El servidor no terminó la transcripción".into()),
    }
}

/// The `session.config` of the speech socket, from a `/v1/audio/speech` body.
fn speech_config(request: &Value) -> Result<(Value, String), String> {
    let mut config = request.as_object().cloned().ok_or("Petición no válida")?;
    let text = match config.remove("input") {
        Some(Value::String(text)) => text,
        _ => return Err("Falta el texto".into()),
    };
    config.insert("type".into(), "session.config".into());
    config.insert("response_format".into(), "pcm".into());
    config.insert("stream_audio".into(), true.into());
    Ok((config.into(), text))
}

/// Speaks `request` as it is generated and returns the whole of it as WAV.
pub async fn speak(
    server: &Server,
    request: &Value,
    mut emit: impl FnMut(SpeechEvent),
) -> Result<Vec<u8>, String> {
    let (config, text) = speech_config(request)?;
    let mut socket = server.socket("/v1/audio/speech/stream").await?;
    send(&mut socket, config).await?;
    send(&mut socket, json!({ "type": "input.text", "text": text })).await?;
    send(&mut socket, json!({ "type": "input.done" })).await?;

    let mut player: Option<Player> = None;
    let mut rate = audio::RATE;
    let mut pcm = Vec::new();
    loop {
        match receive(&mut socket).await? {
            Message::Binary(piece) => {
                let player = match &mut player {
                    Some(player) => player,
                    none => {
                        emit(SpeechEvent::Playing);
                        none.insert(Player::open(rate)?)
                    }
                };
                player.push(&piece);
                pcm.extend_from_slice(&piece);
            }
            Message::Text(text) => {
                let event = parse(&text)?;
                match event["type"].as_str().unwrap_or_default() {
                    "audio.start" => {
                        rate = event["sample_rate"]
                            .as_u64()
                            .map_or(audio::RATE, |r| r as u32);
                    }
                    "error" => return Err(error_of(&event)),
                    "session.done" => break,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let _ = send(&mut socket, json!({ "type": "session.close" })).await;
    let Some(player) = &player else {
        return Err("El servidor no devolvió audio".into());
    };
    if !player.drain().await {
        let message = "La salida de audio dejó de responder antes de terminar".into();
        emit(SpeechEvent::Interrupted { message });
    }
    Ok(audio::wav(rate, &pcm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configures_speech_from_the_request() {
        let request = json!({ "model": "qwen3-tts", "input": "Hola", "voice": "ana", "response_format": "wav" });
        let (config, text) = speech_config(&request).unwrap();
        assert_eq!(text, "Hola");
        assert_eq!(
            config,
            json!({ "type": "session.config", "model": "qwen3-tts", "voice": "ana",
                    "response_format": "pcm", "stream_audio": true })
        );
        assert!(speech_config(&json!({ "voice": "ana" })).is_err());
    }

    #[test]
    fn forgives_only_an_empty_commit() {
        assert!(nothing_left("commit requires at least 100 ms of audio"));
        assert!(nothing_left("the audio buffer is empty"));
        assert!(!nothing_left("transcription queue is full"));
    }

    #[test]
    fn reads_transcription_events() {
        let delta = json!({ "type": "conversation.item.input_audio_transcription.delta",
                            "item_id": "a", "delta": "ho" });
        assert_eq!(
            transcript(&delta).unwrap(),
            Some(LiveEvent::Delta {
                item: "a".into(),
                text: "ho".into()
            })
        );
        let failed = json!({ "type": "conversation.item.input_audio_transcription.failed",
                             "error": { "message": "no" } });
        assert_eq!(transcript(&failed), Err("no".into()));
        assert_eq!(transcript(&json!({ "type": "session.updated" })), Ok(None));
    }
}
