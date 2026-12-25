mod connection;
mod gufo;
mod tunnel;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::ipc::Channel;
use tauri::{Manager, RunEvent, State};
use tokio::sync::oneshot;

use connection::Profile;
use gufo::{ChatEvent, Message, Server, Status};
use tunnel::Tunnel;

struct Session {
    server: Server,
    /// Closed when the session is dropped.
    tunnel: Option<Tunnel>,
}

#[derive(Default)]
struct App {
    session: tokio::sync::Mutex<Option<Session>>,
    /// Running answers, by the frontend's id.
    chats: Mutex<HashMap<u64, oneshot::Sender<()>>>,
}

#[tauri::command]
async fn connect(app: State<'_, App>, profile: Profile) -> Result<Status, String> {
    let mut session = app.session.lock().await;
    app.chats.lock().unwrap().clear();
    *session = None;

    let (base_url, tunnel) = match profile {
        Profile::Local { port } => (format!("http://127.0.0.1:{port}"), None),
        Profile::Url { base_url } => (connection::base_url(&base_url)?, None),
        Profile::Ssh {
            destination,
            ssh_port,
            remote_port,
        } => {
            let tunnel = Tunnel::open(&destination, ssh_port, remote_port).await?;
            (
                format!("http://127.0.0.1:{}", tunnel.local_port),
                Some(tunnel),
            )
        }
    };
    let server = Server::new(base_url)?;
    let status = server.status().await;
    *session = Some(Session { server, tunnel });
    Ok(status)
}

#[tauri::command]
async fn disconnect(app: State<'_, App>) -> Result<(), String> {
    app.chats.lock().unwrap().clear();
    *app.session.lock().await = None;
    Ok(())
}

#[tauri::command]
async fn status(app: State<'_, App>) -> Result<Status, String> {
    let server = {
        let mut session = app.session.lock().await;
        let session = session.as_mut().ok_or("Sin conexión")?;
        if session.tunnel.as_mut().is_some_and(|t| !t.is_alive()) {
            return Ok(Status::Offline {
                message: "El túnel SSH se cerró".into(),
            });
        }
        session.server.clone()
    };
    Ok(server.status().await)
}

#[tauri::command]
async fn chat(
    app: State<'_, App>,
    id: u64,
    model: String,
    messages: Vec<Message>,
    on_event: Channel<ChatEvent>,
) -> Result<(), String> {
    let server = {
        let session = app.session.lock().await;
        session.as_ref().ok_or("Sin conexión")?.server.clone()
    };
    let (stop, stopped) = oneshot::channel();
    app.chats.lock().unwrap().insert(id, stop);

    let result = tokio::select! {
        result = server.chat(&model, &messages, |event| { let _ = on_event.send(event); }) => result,
        // Fires on cancel_chat, and when a disconnect drops the sender.
        _ = stopped => {
            let _ = on_event.send(ChatEvent::Done { finish_reason: "cancelled".into() });
            Ok(())
        }
    };
    app.chats.lock().unwrap().remove(&id);
    result
}

#[tauri::command]
fn cancel_chat(app: State<'_, App>, id: u64) {
    if let Some(stop) = app.chats.lock().unwrap().remove(&id) {
        let _ = stop.send(());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            status,
            chat,
            cancel_chat
        ])
        .build(tauri::generate_context!())
        .expect("error while building the application")
        .run(|handle, event| {
            // The process exits without dropping the state: close the tunnel here.
            if let RunEvent::Exit = event
                && let Ok(mut session) = handle.state::<App>().session.try_lock()
            {
                *session = None;
            }
        });
}
