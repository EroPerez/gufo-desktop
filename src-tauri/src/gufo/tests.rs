use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

/// Answers each connection with the response for its path, in small pieces.
async fn fake(routes: &'static [(&'static str, &'static str, &'static str)]) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut chunk = [0; 4096];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = socket.read(&mut chunk).await.unwrap();
                    request.extend_from_slice(&chunk[..n]);
                }
                let request = String::from_utf8_lossy(&request);
                let path = request.split(' ').nth(1).unwrap();
                let (_, status, body) = routes.iter().find(|r| r.0 == path).unwrap();
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(head.as_bytes()).await.unwrap();
                for piece in body.as_bytes().chunks(7) {
                    socket.write_all(piece).await.unwrap();
                    socket.flush().await.unwrap();
                }
                // Drain the request body before closing.
                socket.shutdown().await.unwrap();
                while socket.read(&mut chunk).await.unwrap_or(0) > 0 {}
            });
        }
    });
    Server::new(format!("http://{address}")).unwrap()
}

async fn collect(server: &Server) -> (Vec<ChatEvent>, Result<(), String>) {
    let mut events = Vec::new();
    let message = Message {
        role: "user".into(),
        content: "hola".into(),
    };
    let result = server
        .chat("qwen", &[message], &ChatOptions::default(), |e| {
            events.push(e)
        })
        .await;
    (events, result)
}

#[tokio::test]
async fn reports_ready_with_models() {
    let server = fake(&[
        ("/ready", "200 OK", r#"{"status":"ready"}"#),
        (
            "/v1/models",
            "200 OK",
            r#"{"data":[{"id":"qwen","context_length":4096}]}"#,
        ),
    ])
    .await;
    assert_eq!(
        server.status().await,
        Status::Ready {
            models: vec![Model {
                id: "qwen".into(),
                context_length: Some(4096)
            }]
        }
    );
}

#[tokio::test]
async fn reports_loading() {
    let server = fake(&[(
        "/ready",
        "503 Service Unavailable",
        r#"{"error":{"message":"Loading model","code":"loading"},"progress":0.05,"message":"Loading weights"}"#,
    )])
    .await;
    assert_eq!(
        server.status().await,
        Status::Loading {
            progress: 0.05,
            message: "Loading weights".into()
        }
    );
}

#[tokio::test]
async fn reports_offline() {
    let server = Server::new("http://127.0.0.1:1".into()).unwrap();
    assert!(matches!(server.status().await, Status::Offline { .. }));
}

#[tokio::test]
async fn streams_an_answer() {
    let server = fake(&[(
        "/v1/chat/completions",
        "200 OK",
        ": keepalive\n\n\
         data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"pienso\"}}]}\n\n\
         data: {\"choices\":[{\"delta\":{\"content\":\"¡Señal!\"}}]}\r\n\r\n\
         data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
         data: [DONE]\n\n",
    )])
    .await;
    let (events, result) = collect(&server).await;
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            ChatEvent::Delta {
                content: String::new(),
                reasoning: "pienso".into()
            },
            ChatEvent::Delta {
                content: "¡Señal!".into(),
                reasoning: String::new()
            },
            ChatEvent::Done {
                finish_reason: "stop".into()
            },
        ]
    );
}

#[tokio::test]
async fn reports_an_error_inside_the_stream() {
    let server = fake(&[(
        "/v1/chat/completions",
        "200 OK",
        "data: {\"error\":{\"message\":\"device lost\",\"code\":\"device_lost\"}}\n\ndata: [DONE]\n\n",
    )])
    .await;
    assert_eq!(collect(&server).await.1, Err("device lost".into()));
}

#[tokio::test]
async fn reports_a_truncated_stream() {
    let server = fake(&[(
        "/v1/chat/completions",
        "200 OK",
        "data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n",
    )])
    .await;
    assert!(collect(&server).await.1.is_err());
}

#[tokio::test]
async fn reports_a_refused_request() {
    let server = fake(&[(
        "/v1/chat/completions",
        "404 Not Found",
        r#"{"error":{"message":"model not found"}}"#,
    )])
    .await;
    assert_eq!(collect(&server).await.1, Err("model not found".into()));
}

#[test]
fn sends_only_the_options_that_are_set() {
    let mut body = json!({});
    let options = ChatOptions {
        max_tokens: Some(64),
        ..ChatOptions::default()
    };
    options.apply(&mut body);
    assert_eq!(body, json!({ "max_tokens": 64 }));
}

fn get(path: &str) -> ApiRequest {
    ApiRequest {
        method: "GET".into(),
        path: path.into(),
        json: None,
        fields: Vec::new(),
        files: Vec::new(),
    }
}

#[tokio::test]
async fn requests_return_the_body_or_the_server_error() {
    let server = fake(&[
        ("/v1/audio/voices", "200 OK", "hola"),
        (
            "/v1/videos/x",
            "404 Not Found",
            r#"{"error":{"message":"no such job"}}"#,
        ),
    ])
    .await;
    let response = server.request(get("/v1/audio/voices")).await.unwrap();
    assert_eq!(response.body, "aG9sYQ==");
    let error = server.request(get("/v1/videos/x")).await.unwrap_err();
    assert_eq!(error, "no such job");
    assert!(server.request(get("/metrics")).await.is_err());
    assert!(server.request(get("/v1/../metrics")).await.is_err());
}

#[test]
fn builds_multipart_bodies() {
    let upload = |data: &str, mime: &str| Upload {
        field: "file".into(),
        name: "a.wav".into(),
        mime: mime.into(),
        data: data.into(),
    };
    assert!(multipart(Vec::new(), vec![upload("aGk=", "")]).is_ok());
    assert!(multipart(Vec::new(), vec![upload("!", "audio/wav")]).is_err());
}
