//! An AppImage installs nothing, so the desktop has no icon for it in the
//! launcher or the task bar. It registers itself each time it starts, which
//! also follows the file if it was moved.

use std::path::Path;

/// Named after the program, which is how Wayland matches a window to its entry.
const ENTRY: &str = "applications/gufo-desktop.desktop";
/// Where the packages put theirs; one launcher is enough.
const INSTALLED: &str = "/usr/share/applications/Gufo Desktop.desktop";

const ICONS: [(&str, &[u8]); 4] = [
    ("48x48", include_bytes!("../icons/48x48.png")),
    ("128x128", include_bytes!("../icons/128x128.png")),
    ("256x256", include_bytes!("../icons/256x256.png")),
    ("512x512", include_bytes!("../icons/512x512.png")),
];

pub fn register() {
    let Some(appimage) = std::env::var_os("APPIMAGE") else {
        return;
    };
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local").join("share")));
    if let (Some(data), Some(appimage)) = (data, appimage.to_str())
        && !Path::new(INSTALLED).exists()
        && let Err(e) = write(&data, appimage)
    {
        eprintln!("No se pudo crear el lanzador: {e}");
    }
}

/// A path as an argument of `Exec`, escaped for both readings of the value.
fn quoted(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

fn write(data: &Path, appimage: &str) -> std::io::Result<()> {
    for (size, icon) in ICONS {
        let folder = data.join("icons/hicolor").join(size).join("apps");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("gufo-desktop.png"), icon)?;
    }
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Gufo Desktop\n\
         Comment=Cliente de escritorio de Gufo\n\
         Exec={}\n\
         Icon=gufo-desktop\n\
         StartupWMClass=gufo-desktop\n\
         Terminal=false\n\
         Categories=Utility;\n",
        quoted(appimage)
    );
    let file = data.join(ENTRY);
    std::fs::create_dir_all(data.join("applications"))?;
    std::fs::write(file, entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_launcher_with_its_icons() {
        let data = std::env::temp_dir().join(format!("gufo-entry-{}", std::process::id()));
        write(&data, "/home/a b/Gufo $1 50%.AppImage").unwrap();
        let entry = std::fs::read_to_string(data.join(ENTRY)).unwrap();
        assert!(
            entry.contains("\nExec=\"/home/a b/Gufo \\\\$1 50%%.AppImage\"\n"),
            "{entry}"
        );
        assert!(
            data.join("icons/hicolor/256x256/apps/gufo-desktop.png")
                .is_file()
        );
        std::fs::remove_dir_all(&data).unwrap();
    }
}
