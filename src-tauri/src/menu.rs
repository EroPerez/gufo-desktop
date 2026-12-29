//! The menu bar. An item only tells the page which one was picked, except
//! "quit": the page holds the state every action depends on.

use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};

/// (id, label, shortcut). An id of "-" is a separator.
type Entry = (&'static str, &'static str, Option<&'static str>);

const SEPARATOR: Entry = ("-", "", None);

const CHAT: &[Entry] = &[
    ("chat.new", "Nuevo chat", Some("CmdOrCtrl+N")),
    ("chat.history", "Buscar conversaciones", Some("CmdOrCtrl+H")),
    ("chat.export", "Exportar a Markdown", None),
    ("view.chat", "Ir al chat", Some("CmdOrCtrl+1")),
    SEPARATOR,
    ("chat.stop", "Detener respuesta", None),
];
const MEDIA: &[Entry] = &[
    (
        "view.audio",
        "Audio: voz y transcripción",
        Some("CmdOrCtrl+6"),
    ),
    ("view.image", "Imagen", Some("CmdOrCtrl+7")),
    ("view.video", "Video", Some("CmdOrCtrl+8")),
    (
        "view.tools",
        "Otras: embeddings, reranking, 3D…",
        Some("CmdOrCtrl+9"),
    ),
    SEPARATOR,
    ("audio.transcribe", "Transcribir audio", None),
    ("audio.speak", "Texto a voz", None),
    ("audio.live", "Transcribir en vivo", None),
    ("audio.music", "Música", None),
    ("audio.sound", "Efectos de sonido", None),
    SEPARATOR,
    ("image.generate", "Generar imagen", None),
    ("image.edit", "Editar imagen", None),
    ("image.upscale", "Ampliar imagen", None),
    SEPARATOR,
    ("video.generate", "Generar video", None),
    ("video.upscale", "Ampliar video", None),
    ("video.interpolate", "Interpolar fotogramas", None),
    SEPARATOR,
    ("tools.embeddings", "Embeddings", None),
    ("tools.rerank", "Reranking", None),
    ("tools.decision", "Decisiones", None),
    ("tools.object", "Objetos 3D", None),
];
const MODELS: &[Entry] = &[
    ("view.models", "Ver modelos", Some("CmdOrCtrl+2")),
    ("models.gufo", "Modelos de gufo", None),
    ("models.strix", "Modelos de strix-serve", None),
    SEPARATOR,
    ("models.reload", "Recargar lista", None),
    ("models.update", "Actualizar descargados", None),
];
const EXTENSIONS: &[Entry] = &[
    ("view.extensions", "Ver extensiones", Some("CmdOrCtrl+3")),
    ("extensions.install", "Instalar extensión…", None),
    SEPARATOR,
    ("extensions.reload", "Recargar lista", None),
    ("extensions.update", "Actualizar todas", None),
];
const SERVER: &[Entry] = &[
    ("view.server", "Ver servidor", Some("CmdOrCtrl+4")),
    SEPARATOR,
    ("server.start", "Arrancar gufo serve", None),
    ("server.stop", "Detener gufo serve", None),
];
const STACK: &[Entry] = &[
    ("stack.panel", "Levantar o configurar…", None),
    ("stack.config", "Ficheros de configuración", None),
    ("stack.down", "Detener todo", None),
    SEPARATOR,
    ("stack.status", "Estado", None),
    ("stack.ps", "Modelos levantados", None),
    ("stack.metrics", "Métricas", None),
    ("stack.profiles", "Perfiles", None),
    ("stack.logs", "Seguir logs", None),
    SEPARATOR,
    ("stack.update", "Actualizar Gufo", None),
    ("diagnose.strix", "Doctor", None),
];
const CONNECTION: &[Entry] = &[
    ("view.connection", "Ver conexión", Some("CmdOrCtrl+5")),
    SEPARATOR,
    ("connection.connect", "Conectar", None),
    ("connection.disconnect", "Desconectar", None),
];
const SETTINGS: &[Entry] = &[
    ("view.settings", "Abrir ajustes", Some("CmdOrCtrl+,")),
    SEPARATOR,
    ("theme.system", "Tema del sistema", None),
    ("theme.light", "Tema claro", None),
    ("theme.dark", "Tema oscuro", None),
    SEPARATOR,
    ("diagnose.gufo", "Diagnóstico de gufo", None),
    ("update.gufo", "Actualizar gufo", None),
];

fn submenu(app: &AppHandle, title: &str, entries: &[Entry]) -> tauri::Result<Submenu<Wry>> {
    let menu = Submenu::new(app, title, true)?;
    for &(id, label, shortcut) in entries {
        if id == "-" {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            menu.append(&MenuItem::with_id(app, id, label, true, shortcut)?)?;
        }
    }
    Ok(menu)
}

fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    // PredefinedMenuItem::quit does nothing on Linux.
    let quit = MenuItem::with_id(app, "quit", "Salir", true, Some("CmdOrCtrl+Q"))?;
    let about = PredefinedMenuItem::about(
        app,
        Some("Acerca de Gufo Desktop"),
        Some(AboutMetadata {
            name: Some("Gufo Desktop".into()),
            version: Some(app.package_info().version.to_string()),
            ..AboutMetadata::default()
        }),
    )?;
    let server = submenu(app, "Servidor", SERVER)?;
    server.append(&PredefinedMenuItem::separator(app)?)?;
    server.append(&submenu(app, "strix-serve", STACK)?)?;

    let menu = Menu::new(app)?;
    // On macOS the first submenu is the application's, and copy and paste
    // only work from an Edit menu.
    menu.append(&Submenu::with_items(app, "Archivo", true, &[&quit])?)?;
    #[cfg(target_os = "macos")]
    menu.append(&Submenu::with_items(
        app,
        "Editar",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?)?;
    menu.append(&submenu(app, "Chat", CHAT)?)?;
    menu.append(&submenu(app, "Multimedia", MEDIA)?)?;
    menu.append(&submenu(app, "Modelos", MODELS)?)?;
    menu.append(&submenu(app, "Extensiones", EXTENSIONS)?)?;
    menu.append(&server)?;
    menu.append(&submenu(app, "Conexión", CONNECTION)?)?;
    menu.append(&submenu(app, "Ajustes", SETTINGS)?)?;
    menu.append(&Submenu::with_items(app, "Ayuda", true, &[&about])?)?;
    Ok(menu)
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    app.set_menu(build(app)?)?;
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "quit" => app.exit(0),
        id => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.emit("menu", id);
            }
        }
    });
    Ok(())
}
