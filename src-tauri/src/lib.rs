mod audio;
mod chats;
mod connection;
mod container;
#[cfg(target_os = "linux")]
mod desktop_entry;
mod discover;
mod engine;
mod external;
mod files;
mod gufo;
mod host_env;
mod live;
mod menu;
mod process;
mod strix_files;
mod tunnel;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;

use base64::prelude::{BASE64_STANDARD, Engine};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, RunEvent, State};
use tokio::sync::oneshot;

use connection::Profile;
use container::{Container, Host, Runtime};
use engine::{Action, Backend, Kind, Listing};
use gufo::{ApiRequest, ApiResponse, ChatEvent, ChatOptions, Message, Server, Status};
use live::{LiveEvent, SpeechEvent};
use process::{Invocation, LaunchConfig, LogBatch, Process, Target};
use strix_files::ConfigFile;
use tunnel::Tunnel;

struct Session {
    server: Server,
    /// Closed when the session is dropped.
    tunnel: Option<Tunnel>,
}

#[derive(Default)]
struct App {
    session: tokio::sync::Mutex<Option<Session>>,
    /// Connections to other ports, for the modalities served apart from the
    /// connected server. Keyed by their profile.
    extra: tokio::sync::Mutex<HashMap<String, Session>>,
    /// The `gufo serve` processes the app started, one per modality. They
    /// outlive connections.
    servers: tokio::sync::Mutex<HashMap<String, Process>>,
    /// The download, build or stack command of each engine, so that one engine
    /// never waits for the other.
    jobs: tokio::sync::Mutex<HashMap<Kind, Process>>,
    /// Running answers and requests, by the frontend's id.
    chats: Mutex<HashMap<u64, oneshot::Sender<()>>>,
}

async fn open(profile: Profile) -> Result<Session, String> {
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
    Ok(Session { server, tunnel })
}

#[tauri::command]
async fn connect(app: State<'_, App>, profile: Profile) -> Result<Status, String> {
    let mut session = app.session.lock().await;
    app.chats.lock().unwrap().clear();
    app.extra.lock().await.clear();
    *session = None;

    let opened = open(profile).await?;
    let status = opened.server.status().await;
    *session = Some(opened);
    Ok(status)
}

#[tauri::command]
async fn disconnect(app: State<'_, App>) -> Result<(), String> {
    app.chats.lock().unwrap().clear();
    app.extra.lock().await.clear();
    *app.session.lock().await = None;
    Ok(())
}

/// The server a request goes to: the connected one, or the one of `profile`.
async fn server_for(app: &App, profile: Option<Profile>) -> Result<Server, String> {
    let Some(profile) = profile else {
        let session = app.session.lock().await;
        return Ok(session.as_ref().ok_or("Sin conexión")?.server.clone());
    };
    let key = format!("{profile:?}");
    let mut extra = app.extra.lock().await;
    let alive = extra
        .get_mut(&key)
        .is_some_and(|s| s.tunnel.as_mut().is_none_or(Tunnel::is_alive));
    if !alive {
        extra.insert(key.clone(), open(profile).await?);
    }
    Ok(extra[&key].server.clone())
}

/// One call to a modality's HTTP API. `cancel_chat` with the same id drops it,
/// which closes the connection.
#[tauri::command]
async fn api_request(
    app: State<'_, App>,
    id: u64,
    profile: Option<Profile>,
    request: ApiRequest,
) -> Result<ApiResponse, String> {
    let (stop, stopped) = oneshot::channel();
    app.chats.lock().unwrap().insert(id, stop);

    let result = tokio::select! {
        result = async { server_for(&app, profile).await?.request(request).await } => result,
        _ = stopped => Err("Cancelado".into()),
    };
    app.chats.lock().unwrap().remove(&id);
    result
}

/// Opens a link in the browser, which on Linux must not inherit the AppImage.
#[tauri::command]
async fn open_link(url: String) -> Result<(), String> {
    if !["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        return Err(format!("Enlace no admitido: {url}"));
    }
    #[cfg(target_os = "linux")]
    {
        let mut command = tokio::process::Command::new("xdg-open");
        command.arg(&url);
        host_env::restore(command.as_std_mut());
        let mut child = command
            .spawn()
            .map_err(|e| format!("No se pudo abrir el enlace: {e}"))?;
        // Waited for, so that it does not stay as a zombie.
        tauri::async_runtime::spawn(async move { child.wait().await });
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
    }
}

/// The gufo servers running where `profile` points.
#[tauri::command]
async fn discover_servers(
    profile: Profile,
    ports: Vec<u16>,
) -> Result<Vec<discover::Found>, String> {
    discover::discover(profile, ports).await
}

/// Writes a result to the downloads folder and says where it ended up.
#[tauri::command]
async fn save_file(app: AppHandle, name: String, data: String) -> Result<String, String> {
    // Linux without xdg-user-dirs has no downloads folder to name.
    let folder = app
        .path()
        .download_dir()
        .or_else(|_| app.path().home_dir().map(|home| home.join("Downloads")))
        .map_err(|e| e.to_string())?;
    let path = files::save(&folder, &name, &data)?;
    Ok(path.display().to_string())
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

/// Transcribes the microphone until `cancel_chat` with the same id, which
/// ends the recording and still returns the last words.
#[tauri::command]
async fn transcribe_live(
    app: State<'_, App>,
    id: u64,
    profile: Option<Profile>,
    language: String,
    on_event: Channel<LiveEvent>,
) -> Result<(), String> {
    let (stop, mut stopped) = oneshot::channel();
    app.chats.lock().unwrap().insert(id, stop);
    let result = async {
        // Opening a tunnel can take a while; stopping then records nothing.
        let server = tokio::select! {
            server = server_for(&app, profile) => server?,
            _ = &mut stopped => return Ok(()),
        };
        let record = || {
            let (chunks, audio) = tokio::sync::mpsc::unbounded_channel();
            Ok((audio::record(chunks)?, audio))
        };
        live::transcribe(&server, &language, record, stopped, |event| {
            let _ = on_event.send(event);
        })
        .await
    }
    .await;
    app.chats.lock().unwrap().remove(&id);
    result
}

/// Plays speech while it is generated and returns it whole.
#[tauri::command]
async fn speak_live(
    app: State<'_, App>,
    id: u64,
    profile: Option<Profile>,
    request: serde_json::Value,
    on_event: Channel<SpeechEvent>,
) -> Result<ApiResponse, String> {
    let (stop, stopped) = oneshot::channel();
    app.chats.lock().unwrap().insert(id, stop);

    let result = tokio::select! {
        result = async {
            let server = server_for(&app, profile).await?;
            live::speak(&server, &request, |event| { let _ = on_event.send(event); }).await
        } => result.map(|wav| ApiResponse {
            content_type: "audio/wav".into(),
            body: BASE64_STANDARD.encode(wav),
        }),
        // Dropping the connection and the player silences it.
        _ = stopped => Err("Cancelado".into()),
    };
    app.chats.lock().unwrap().remove(&id);
    result
}

fn chats_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(data.join("chats"))
}

#[tauri::command]
fn list_chats(app: AppHandle) -> Result<Vec<chats::Summary>, String> {
    chats::list(&chats_folder(&app)?)
}

#[tauri::command]
fn load_chat(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    chats::load(&chats_folder(&app)?, &id)
}

#[tauri::command]
fn save_chat(app: AppHandle, id: String, chat: serde_json::Value) -> Result<(), String> {
    chats::save(&chats_folder(&app)?, &id, &chat)
}

#[tauri::command]
fn delete_chat(app: AppHandle, id: String) -> Result<(), String> {
    chats::delete(&chats_folder(&app)?, &id)
}

#[tauri::command]
async fn read_config(target: Target, file: ConfigFile) -> Result<String, String> {
    process::query(&target, &strix_files::read(file)).await
}

#[tauri::command]
async fn write_config(
    target: Target,
    file: ConfigFile,
    content: String,
    expected: Option<String>,
) -> Result<bool, String> {
    let (invocation, input) = strix_files::write(file, &content, expected.as_deref())?;
    let said = process::query_with_input(&target, &invocation, input).await?;
    Ok(said.trim() != "conflict")
}

/// Containers are only run on this machine.
fn check_local(target: &Target, runtime: Runtime) -> Result<(), String> {
    if runtime != Runtime::Native && !matches!(target, Target::Local) {
        return Err("Podman y Docker solo se usan en este equipo".into());
    }
    Ok(())
}

/// Before a container starts: its folders, which Docker would otherwise create
/// as root, and no leftover with its name.
async fn prepare(
    target: &Target,
    folders: Option<[String; 2]>,
    leftover: Option<&Invocation>,
) -> Result<(), String> {
    for folder in folders.into_iter().flatten() {
        std::fs::create_dir_all(&folder).map_err(|e| format!("No se pudo crear {folder}: {e}"))?;
    }
    if let Some(leftover) = leftover {
        let _ = process::query(target, leftover).await;
    }
    Ok(())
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
    check_local(&target, config.runtime)?;
    let mut argv = process::serve_arguments(&config)?;
    let mut cleanup = None;
    let mut mounted = None;
    let invocation = if config.runtime == Runtime::Native {
        Invocation {
            argv,
            env: engine::environment(&config.models_dir, &config.extensions_dir),
        }
    } else {
        let container = Container {
            runtime: config.runtime,
            image: &config.image,
            models_dir: &config.models_dir,
            extensions_dir: &config.extensions_dir,
        };
        let host = Host::probe(config.runtime)?;
        let name = format!("gufo-desktop-{}", config.modality);
        // Inside, gufo listens on every address and Podman or Docker publishes
        // the port on this machine only.
        argv.remove(0);
        argv[2] = "0.0.0.0".into();
        argv[4] = "8080".into();
        cleanup = Some(container.remove(&name));
        mounted = Some(container.folders(&host));
        container.run(&host, Some(&name), Some(config.port), &argv)?
    };
    let mut servers = app.servers.lock().await;
    if servers
        .get(&config.modality)
        .is_some_and(Process::is_running)
    {
        return Err("Ya hay un servidor de esta modalidad en marcha".into());
    }
    prepare(&target, mounted, cleanup.as_ref()).await?;
    let server = Process::start(&target, &invocation, cleanup)?;
    servers.insert(config.modality, server);
    Ok(())
}

#[tauri::command]
async fn stop_server(app: State<'_, App>, modality: String) -> Result<(), String> {
    let stopped = app
        .servers
        .lock()
        .await
        .get_mut(&modality)
        .map(Process::request_stop);
    finish(stopped).await;
    Ok(())
}

/// Stops the server on `port`, however it was started.
#[tauri::command]
async fn stop_external(target: Target, port: u16) -> Result<(), String> {
    if matches!(target, Target::Local) && !cfg!(target_os = "linux") {
        return Err("Solo se pueden detener otros servidores en Linux".into());
    }
    process::query(&target, &external::stop(port)).await?;
    Ok(())
}

/// Log lines from `after` on, and whether the server still runs.
#[tauri::command]
async fn server_logs(
    app: State<'_, App>,
    modality: String,
    after: u64,
) -> Result<LogBatch, String> {
    let servers = app.servers.lock().await;
    Ok(servers
        .get(&modality)
        .map(|p| p.logs(after))
        .unwrap_or_default())
}

/// The modalities whose server is running.
#[tauri::command]
async fn running_servers(app: State<'_, App>) -> Result<Vec<String>, String> {
    let servers = app.servers.lock().await;
    Ok(servers
        .iter()
        .filter(|(_, p)| p.is_running())
        .map(|(modality, _)| modality.clone())
        .collect())
}

/// Models or extensions, as the JSON gufo prints.
#[tauri::command]
async fn list(target: Target, backend: Backend, listing: Listing) -> Result<String, String> {
    check_local(&target, backend.runtime)?;
    let folders = match backend.container() {
        Some(container) => Some(container.folders(&Host::probe(backend.runtime)?)),
        None => None,
    };
    prepare(&target, folders, None).await?;
    process::query(&target, &engine::listing(&backend, listing)?).await
}

#[tauri::command]
async fn run_action(
    app: State<'_, App>,
    target: Target,
    backend: Backend,
    action: Action,
) -> Result<(), String> {
    // strix-serve takes the runtime as an argument, over SSH too.
    let runtime = backend.container().map_or(Runtime::Native, |c| c.runtime);
    check_local(&target, runtime)?;
    let invocation = engine::action(&backend, &action)?;
    let (folders, cleanup) = match backend.container() {
        Some(container) => (
            Some(container.folders(&Host::probe(runtime)?)),
            Some(container.remove(engine::JOB_CONTAINER)),
        ),
        None => (None, None),
    };
    let mut jobs = app.jobs.lock().await;
    if jobs.get(&backend.kind).is_some_and(Process::is_running) {
        return Err("Espera a que termine la tarea en curso o cancélala".into());
    }
    prepare(&target, folders, cleanup.as_ref()).await?;
    let job = Process::start(&target, &invocation, cleanup)?;
    jobs.insert(backend.kind, job);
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
        .plugin(tauri_plugin_opener::init())
        .manage(App::default())
        .setup(|app| {
            #[cfg(target_os = "linux")]
            desktop_entry::register();
            Ok(menu::install(app.handle())?)
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            status,
            chat,
            cancel_chat,
            start_server,
            stop_server,
            stop_external,
            server_logs,
            running_servers,
            api_request,
            discover_servers,
            open_link,
            save_file,
            list,
            run_action,
            cancel_action,
            action_logs,
            transcribe_live,
            speak_live,
            list_chats,
            load_chat,
            save_chat,
            delete_chat,
            read_config,
            write_config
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
                    for server in app.servers.lock().await.values_mut() {
                        server.request_stop().await;
                    }
                });
                if let Ok(mut session) = app.session.try_lock() {
                    *session = None;
                }
                if let Ok(mut extra) = app.extra.try_lock() {
                    extra.clear();
                }
            }
        });
}
