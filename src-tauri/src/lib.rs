mod connection;
mod engine;
mod gufo;
mod menu;
mod process;
mod tunnel;

use std::collections::HashMap;
use std::future::Future;
use std::sync::Mutex;

use tauri::ipc::Channel;
use tauri::{Manager, RunEvent, State};
use tokio::sync::oneshot;

use connection::Profile;
use engine::{Action, Backend, Kind, Listing};
use gufo::{ChatEvent, ChatOptions, Message, Server, Status};
use process::{Invocation, LaunchConfig, LogBatch, Process, Target};
use tunnel::Tunnel;

struct Session {
    server: Server,
    /// Closed when the session is dropped.
    tunnel: Option<Tunnel>,
}

#[derive(Default)]
struct App {
    session: tokio::sync::Mutex<Option<Session>>,
    /// The `gufo serve` the app started. It outlives connections.
    server: tokio::sync::Mutex<Option<Process>>,
    /// The download, build or stack command of each engine, so that one engine
    /// never waits for the other.
    jobs: tokio::sync::Mutex<HashMap<Kind, Process>>,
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
    options: ChatOptions,
    on_event: Channel<ChatEvent>,
) -> Result<(), String> {
    let server = {
        let session = app.session.lock().await;
        session.as_ref().ok_or("Sin conexión")?.server.clone()
    };
    let (stop, stopped) = oneshot::channel();
    app.chats.lock().unwrap().insert(id, stop);

    let result = tokio::select! {
        result = server.chat(&model, &messages, &options, |event| { let _ = on_event.send(event); }) => result,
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

/// Stops a process without holding its lock, so that its logs keep flowing.
async fn finish(stopped: Option<impl Future<Output = ()>>) {
    if let Some(stopped) = stopped {
        stopped.await;
    }
}

#[tauri::command]
async fn start_server(
    app: State<'_, App>,
    target: Target,
    config: LaunchConfig,
) -> Result<(), String> {
    let invocation = Invocation {
        argv: process::serve_arguments(&config)?,
        env: engine::environment(&config.models_dir, &config.extensions_dir),
    };
    let mut server = app.server.lock().await;
    if server.as_ref().is_some_and(Process::is_running) {
        return Err("Ya hay un servidor en marcha".into());
    }
    *server = Some(Process::start(&target, &invocation)?);
    Ok(())
}

#[tauri::command]
async fn stop_server(app: State<'_, App>) -> Result<(), String> {
    let stopped = app.server.lock().await.as_mut().map(Process::request_stop);
    finish(stopped).await;
    Ok(())
}

/// Log lines from `after` on, and whether the server still runs.
#[tauri::command]
async fn server_logs(app: State<'_, App>, after: u64) -> Result<LogBatch, String> {
    let server = app.server.lock().await;
    Ok(server.as_ref().map(|p| p.logs(after)).unwrap_or_default())
}

/// Models or extensions, as the JSON gufo prints.
#[tauri::command]
async fn list(target: Target, backend: Backend, listing: Listing) -> Result<String, String> {
    process::query(&target, &engine::listing(&backend, listing)?).await
}

#[tauri::command]
async fn run_action(
    app: State<'_, App>,
    target: Target,
    backend: Backend,
    action: Action,
) -> Result<(), String> {
    let invocation = engine::action(&backend, &action)?;
    let mut jobs = app.jobs.lock().await;
    if jobs.get(&backend.kind).is_some_and(Process::is_running) {
        return Err("Espera a que termine la tarea en curso o cancélala".into());
    }
    jobs.insert(backend.kind, Process::start(&target, &invocation)?);
    Ok(())
}

#[tauri::command]
async fn cancel_action(app: State<'_, App>, kind: Kind) -> Result<(), String> {
    let stopped = app
        .jobs
        .lock()
        .await
        .get_mut(&kind)
        .map(Process::request_stop);
    finish(stopped).await;
    Ok(())
}

#[tauri::command]
async fn action_logs(app: State<'_, App>, kind: Kind, after: u64) -> Result<LogBatch, String> {
    let jobs = app.jobs.lock().await;
    Ok(jobs.get(&kind).map(|p| p.logs(after)).unwrap_or_default())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(App::default())
        .setup(|app| Ok(menu::install(app.handle())?))
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            status,
            chat,
            cancel_chat,
            start_server,
            stop_server,
            server_logs,
            list,
            run_action,
            cancel_action,
            action_logs
        ])
        .build(tauri::generate_context!())
        .expect("error while building the application")
        .run(|handle, event| {
            // The process exits without dropping the state: stop what it runs
            // and close the tunnel here.
            if let RunEvent::Exit = event {
                let app = handle.state::<App>();
                tauri::async_runtime::block_on(async {
                    for job in app.jobs.lock().await.values_mut() {
                        job.request_stop().await;
                    }
                    let stopped = app.server.lock().await.as_mut().map(Process::request_stop);
                    finish(stopped).await;
                });
                if let Ok(mut session) = app.session.try_lock() {
                    *session = None;
                }
            }
        });
}
