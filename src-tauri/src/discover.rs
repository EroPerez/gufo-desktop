//! Which gufo servers are running, however they were started: each one says in
//! `/v1/models` what it serves.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::connection::{Profile, base_url, is_loopback};
use crate::process::{self, Invocation, Target};

const TIMEOUT: Duration = Duration::from_millis(1500);
/// strix-serve counts up from 8080 and the app's own servers from 8091.
const PORTS: std::ops::RangeInclusive<u16> = 8080..=8100;

#[derive(Debug, Serialize, PartialEq)]
pub struct Found {
    pub port: u16,
    pub modality: String,
    pub model: String,
}

/// What a `/v1/models` answer says the server on `port` serves.
fn served(port: u16, body: &str) -> Vec<Found> {
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    let mut found: Vec<Found> = Vec::new();
    for entry in body["data"].as_array().into_iter().flatten() {
        let modality = match entry["capability"].as_str() {
            Some("audio_asr") => "asr".into(),
            Some("audio_tts") => "tts".into(),
            Some(other) => other.replace('_', "-"),
            // Text models have no capability; other APIs must not pass for them.
            None if entry["owned_by"] == "gufo" => "llm".into(),
            None => continue,
        };
        let Some(model) = entry["id"].as_str() else {
            continue;
        };
        // The entries after the first of a modality are aliases.
        if found.iter().all(|f| f.modality != modality) {
            found.push(Found {
                port,
                modality,
                model: model.into(),
            });
        }
    }
    found
}

async fn ask(client: reqwest::Client, port: u16, url: String) -> Vec<Found> {
    let answer = async {
        let response = client.get(url).timeout(TIMEOUT).send().await?;
        response.error_for_status()?.text().await
    };
    answer
        .await
        .map(|body| served(port, &body))
        .unwrap_or_default()
}

/// Asks every address at once.
async fn ask_all(addresses: Vec<(u16, String)>, loopback: bool) -> Result<Vec<Found>, String> {
    let mut builder = reqwest::Client::builder().connect_timeout(TIMEOUT);
    if loopback {
        builder = builder.no_proxy();
    }
    let client = builder.build().map_err(|e| e.to_string())?;
    let asked: Vec<_> = addresses
        .into_iter()
        .map(|(port, url)| tokio::spawn(ask(client.clone(), port, url)))
        .collect();
    let mut found = Vec::new();
    for answer in asked {
        found.extend(answer.await.unwrap_or_default());
    }
    Ok(found)
}

/// The remote script prints `@@<port>` before what each port answered.
fn split(output: &str) -> Vec<Found> {
    output
        .split("\n@@")
        .filter_map(|part| {
            let (port, body) = part.split_once('\n')?;
            Some(served(port.parse().ok()?, body))
        })
        .flatten()
        .collect()
}

/// Looks on the ports gufo is usually served from, plus `extra`.
pub async fn discover(profile: Profile, extra: Vec<u16>) -> Result<Vec<Found>, String> {
    let mut ports: BTreeSet<u16> = PORTS.chain(extra).filter(|p| *p != 0).collect();
    match profile {
        Profile::Local { port } => {
            ports.insert(port);
            let addresses = ports
                .iter()
                .map(|p| (*p, format!("http://127.0.0.1:{p}/v1/models")))
                .collect();
            ask_all(addresses, true).await
        }
        Profile::Url { base_url: input } => {
            let base = base_url(&input)?;
            let url = reqwest::Url::parse(&base).map_err(|e| e.to_string())?;
            if let Some(port) = url.port_or_known_default() {
                ports.insert(port);
            }
            let addresses = ports
                .iter()
                .filter_map(|p| {
                    let mut url = url.clone();
                    url.set_port(Some(*p)).ok()?;
                    let base = url.as_str().trim_end_matches('/');
                    Some((*p, format!("{base}/v1/models")))
                })
                .collect();
            ask_all(addresses, is_loopback(&base)).await
        }
        // One command on the other side rather than a tunnel for every port.
        Profile::Ssh {
            destination,
            ssh_port,
            remote_port,
        } => {
            ports.insert(remote_port);
            let list: Vec<String> = ports.iter().map(u16::to_string).collect();
            let script = format!(
                "for p in {}; do printf '\\n@@%s\\n' $p; curl -s -f -m 1 --noproxy '*' http://127.0.0.1:$p/v1/models; done; true",
                list.join(" ")
            );
            let invocation = Invocation {
                argv: vec!["sh".into(), "-c".into(), script],
                env: Vec::new(),
            };
            let target = Target::Ssh {
                destination,
                ssh_port,
            };
            Ok(split(&process::query(&target, &invocation).await?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn found(port: u16, modality: &str, model: &str) -> Found {
        Found {
            port,
            modality: modality.into(),
            model: model.into(),
        }
    }

    #[test]
    fn reads_what_a_server_serves() {
        let body = r#"{"data":[
            {"id":"gufo/qwen","owned_by":"gufo"},
            {"id":"voz","owned_by":"x","capability":"audio_asr"},
            {"id":"alias","owned_by":"x","capability":"audio_asr"},
            {"id":"m","owned_by":"gufo","capability":"audio_generation"},
            {"id":"other","owned_by":"openai"}]}"#;
        assert_eq!(
            served(1, body),
            [
                found(1, "llm", "gufo/qwen"),
                found(1, "asr", "voz"),
                found(1, "audio-generation", "m")
            ]
        );
        assert!(served(1, "<html>").is_empty());
    }

    #[test]
    fn reads_the_remote_answers() {
        let output = "\n@@8080\n\n@@8081\n{\"data\":[{\"id\":\"v\",\"capability\":\"audio_tts\"}]}";
        assert_eq!(split(output), [found(8081, "tts", "v")]);
    }

    #[tokio::test]
    async fn finds_a_server_on_a_local_port() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = socket.read(&mut [0; 1024]).await;
            let body = r#"{"data":[{"id":"v","capability":"audio_asr"}]}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        });
        let all = discover(Profile::Local { port }, Vec::new()).await.unwrap();
        assert!(all.contains(&found(port, "asr", "v")), "{all:?}");
    }
}
