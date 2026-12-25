//! The parts of gufo's OpenAI-compatible API the app uses.

use std::time::Duration;

use base64::prelude::{BASE64_STANDARD, Engine};
use reqwest::Method;
use reqwest::multipart::{Form, Part};
use reqwest_websocket::{Upgrade, WebSocket};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::connection::is_loopback;

const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    Ready { models: Vec<Model> },
    Loading { progress: f64, message: String },
    Offline { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub context_length: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Generation settings; unset ones keep the server's defaults.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatOptions {
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
    pub reasoning_effort: Option<String>,
}

impl ChatOptions {
    fn apply(&self, body: &mut Value) {
        if let Some(temperature) = self.temperature {
            body["temperature"] = temperature.into();
        }
        if let Some(max_tokens) = self.max_tokens {
            body["max_tokens"] = max_tokens.into();
        }
        if let Some(effort) = &self.reasoning_effort {
            body["reasoning_effort"] = effort.as_str().into();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChatEvent {
    Delta { content: String, reasoning: String },
    Done { finish_reason: String },
}

/// A call to one of the `/v1` routes: JSON, or multipart when it has files.
#[derive(Debug, Deserialize)]
pub struct ApiRequest {
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub json: Option<Value>,
    /// Text fields of a multipart body.
    #[serde(default)]
    pub fields: Vec<(String, String)>,
    #[serde(default)]
    pub files: Vec<Upload>,
}

#[derive(Debug, Deserialize)]
pub struct Upload {
    pub field: String,
    pub name: String,
    pub mime: String,
    /// Base64.
    pub data: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse {
    pub content_type: String,
    /// Base64, since results can be audio, video or meshes.
    pub body: String,
}

fn multipart(fields: Vec<(String, String)>, files: Vec<Upload>) -> Result<Form, String> {
    let mut form = Form::new();
    for (name, value) in fields {
        form = form.text(name, value);
    }
    for file in files {
        let bytes = BASE64_STANDARD
            .decode(&file.data)
            .map_err(|e| format!("Archivo ilegible: {e}"))?;
        let mime = if file.mime.is_empty() {
            "application/octet-stream"
        } else {
            &file.mime
        };
        let part = Part::bytes(bytes)
            .file_name(file.name)
            .mime_str(mime)
            .map_err(|e| e.to_string())?;
        form = form.part(file.field, part);
    }
    Ok(form)
}

#[derive(Clone)]
pub struct Server {
    http: reqwest::Client,
    base_url: String,
}

impl Server {
    pub fn new(base_url: String) -> Result<Self, String> {
        let mut builder = reqwest::Client::builder().connect_timeout(STATUS_TIMEOUT);
        if is_loopback(&base_url) {
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|e| e.to_string())?;
        Ok(Self { http, base_url })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    /// Upgrades one of the live `/v1` routes to a WebSocket.
    pub async fn socket(&self, path: &str) -> Result<WebSocket, String> {
        let response = self
            .http
            .get(self.url(path))
            .upgrade()
            .send()
            .await
            .map_err(|e| format!("No se pudo abrir la conexión en vivo: {e}"))?;
        response.into_websocket().await.map_err(|e| {
            format!("El servidor no admite {path}: {e}. Actualiza gufo y revisa la modalidad.")
        })
    }

    pub async fn status(&self) -> Status {
        match self.try_status().await {
            Ok(status) => status,
            Err(message) => Status::Offline { message },
        }
    }

    async fn try_status(&self) -> Result<Status, String> {
        let ready = self
            .http
            .get(self.url("/ready"))
            .timeout(STATUS_TIMEOUT)
            .send()
            .await
            .map_err(describe)?;
        if !ready.status().is_success() {
            let code = ready.status();
            let body: Value = ready.json().await.unwrap_or_default();
            // While a model loads, every route answers 503 with the stage.
            return match body["progress"].as_f64() {
                Some(progress) => Ok(Status::Loading {
                    progress,
                    message: body["message"].as_str().unwrap_or("Cargando").into(),
                }),
                None => Err(error_message(&body, code)),
            };
        }

        let response = self
            .http
            .get(self.url("/v1/models"))
            .timeout(STATUS_TIMEOUT)
            .send()
            .await
            .map_err(describe)?;
        let code = response.status();
        let body: Value = response.json().await.map_err(describe)?;
        if !code.is_success() {
            return Err(error_message(&body, code));
        }
        let models = body["data"]
            .as_array()
            .ok_or("El servidor no parece ser gufo: falta la lista de modelos")?
            .iter()
            .filter_map(|model| {
                Some(Model {
                    id: model["id"].as_str()?.into(),
                    context_length: model["context_length"].as_u64(),
                })
            })
            .collect();
        Ok(Status::Ready { models })
    }

    pub async fn request(&self, request: ApiRequest) -> Result<ApiResponse, String> {
        let method = match request.method.as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            "DELETE" => Method::DELETE,
            other => return Err(format!("Método no admitido: {other}")),
        };
        // The page only ever needs the API, never another part of the server.
        if !request.path.starts_with("/v1/") || request.path.contains("..") {
            return Err(format!("Ruta no admitida: {}", request.path));
        }
        let mut builder = self.http.request(method, self.url(&request.path));
        if !request.files.is_empty() {
            builder = builder.multipart(multipart(request.fields, request.files)?);
        } else if let Some(json) = &request.json {
            builder = builder.json(json);
        }
        let response = builder.send().await.map_err(describe)?;
        let code = response.status();
        if !code.is_success() {
            let body: Value = response.json().await.unwrap_or_default();
            return Err(error_message(&body, code));
        }
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let body = response.bytes().await.map_err(describe)?;
        Ok(ApiResponse {
            content_type,
            body: BASE64_STANDARD.encode(body),
        })
    }

    /// Streams one answer. Dropping the future closes the connection, which
    /// makes gufo cancel the generation.
    pub async fn chat(
        &self,
        model: &str,
        messages: &[Message],
        options: &ChatOptions,
        mut emit: impl FnMut(ChatEvent),
    ) -> Result<(), String> {
        let mut body = json!({ "model": model, "messages": messages, "stream": true });
        options.apply(&mut body);
        let mut response = self
            .http
            .post(self.url("/v1/chat/completions"))
            .json(&body)
            .send()
            .await
            .map_err(describe)?;
        if !response.status().is_success() {
            let code = response.status();
            let body: Value = response.json().await.unwrap_or_default();
            return Err(error_message(&body, code));
        }

        let mut decoder = SseDecoder::default();
        let mut finish_reason = String::new();
        while let Some(chunk) = response.chunk().await.map_err(describe)? {
            for data in decoder.push(&chunk) {
                if data == "[DONE]" {
                    emit(ChatEvent::Done { finish_reason });
                    return Ok(());
                }
                let value: Value = serde_json::from_str(&data)
                    .map_err(|e| format!("Respuesta ilegible del servidor: {e}"))?;
                if let Some(message) = value["error"]["message"].as_str() {
                    return Err(message.into());
                }
                let choice = &value["choices"][0];
                if let Some(reason) = choice["finish_reason"].as_str() {
                    finish_reason = reason.into();
                }
                let text = |key: &str| choice["delta"][key].as_str().unwrap_or("").to_string();
                let (content, reasoning) = (text("content"), text("reasoning_content"));
                if !content.is_empty() || !reasoning.is_empty() {
                    emit(ChatEvent::Delta { content, reasoning });
                }
            }
        }
        Err("La conexión se cortó antes de terminar la respuesta".into())
    }
}

fn describe(error: reqwest::Error) -> String {
    if error.is_connect() {
        "No hay ningún servidor escuchando ahí".into()
    } else if error.is_timeout() {
        "El servidor no respondió a tiempo".into()
    } else {
        error.to_string()
    }
}

fn error_message(body: &Value, code: reqwest::StatusCode) -> String {
    match body["error"]["message"].as_str() {
        Some(message) => message.into(),
        None => format!("El servidor respondió {code}"),
    }
}

/// Splits a server-sent event stream into the payload of each `data:` line.
/// Comments (gufo's heartbeats) and other fields are skipped.
#[derive(Default)]
struct SseDecoder {
    buffer: Vec<u8>,
}

impl SseDecoder {
    fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(chunk);
        let Some(end) = self.buffer.iter().rposition(|&b| b == b'\n') else {
            return Vec::new();
        };
        // Whole lines only, so a character split across chunks stays intact.
        let lines: Vec<u8> = self.buffer.drain(..=end).collect();
        String::from_utf8_lossy(&lines)
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(|data| data.strip_prefix(' ').unwrap_or(data).to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests;
