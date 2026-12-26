//! An AppImage installs nothing, so the desktop has no icon for it in the
//! launcher or the task bar. It registers itself each time it starts, which
//! also follows the file if it was moved. Once a package is installed, that
//! launcher would be a second one, so it is removed.

use std::path::Path;

/// Named after the program, which is how Wayland matches a window to its entry.
const ENTRY: &str = "applications/gufo-desktop.desktop";
/// Where the packages put theirs; one launcher is enough.
const INSTALLED: &str = "/usr/share/applications/Gufo Desktop.desktop";
/// Tells the launcher written here from one the user made.
const COMMENT: &str = "Comment=Cliente de escritorio de Gufo";

const ICONS: [(&str, &[u8]); 4] = [
    ("48x48", include_bytes!("../icons/48x48.png")),
    ("128x128", include_bytes!("../icons/128x128.png")),
    ("256x256", include_bytes!("../icons/256x256.png")),
    ("512x512", include_bytes!("../icons/512x512.png")),
];

pub fn register() {
    let Some(data) = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local").join("share")))
    else {
        return;
    };
    let done = if Path::new(INSTALLED).exists() {
        remove(&data)
    } else if let Some(appimage) = std::env::var_os("APPIMAGE")
        .as_ref()
        .and_then(|a| a.to_str())
    {
        write(&data, appimage)
    } else {
        return;
    };
    if let Err(e) = done {
        eprintln!("No se pudo actualizar el lanzador: {e}");
    }
}

/// Removes the launcher and icons an AppImage left, if they are still its own.
fn remove(data: &Path) -> std::io::Result<()> {
    let file = data.join(ENTRY);
    let Ok(entry) = std::fs::read_to_string(&file) else {
        return Ok(());
    };
    let ours = entry.lines().any(|l| l == COMMENT)
        && entry
            .lines()
            .any(|l| l.starts_with("Exec=") && l.ends_with(".AppImage\""));
    if !ours {
        return Ok(());
    }
    // The user's icons would also hide the ones of the package.
    for (size, _) in ICONS {
        let icon = data.join("icons/hicolor").join(size).join("apps");
        let _ = std::fs::remove_file(icon.join("gufo-desktop.png"));
    }
    expire_icon_cache(data);
    std::fs::remove_file(file)
}

/// GTK trusts `icon-theme.cache` until the theme's own folder is newer, which
/// changing a file further down does not do: without this, the desktop keeps
/// looking for icons that are gone, or misses the new ones.
fn expire_icon_cache(data: &Path) {
    let _ = std::fs::File::open(data.join("icons/hicolor"))
        .and_then(|d| d.set_modified(std::time::SystemTime::now()));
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
    expire_icon_cache(data);
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Gufo Desktop\n\
         {COMMENT}\n\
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

    #[test]
    fn removes_only_the_launcher_of_an_appimage() {
        let data = std::env::temp_dir().join(format!("gufo-stale-{}", std::process::id()));
        let icon = data.join("icons/hicolor/48x48/apps/gufo-desktop.png");
        remove(&data).unwrap();
        write(&data, "/home/a/Gufo.AppImage").unwrap();
        let theme = std::fs::File::open(data.join("icons/hicolor")).unwrap();
        theme.set_modified(std::time::UNIX_EPOCH).unwrap();
        remove(&data).unwrap();
        assert!(!data.join(ENTRY).exists() && !icon.exists());
        // A newer folder is what makes GTK drop its cache.
        assert!(theme.metadata().unwrap().modified().unwrap() > std::time::UNIX_EPOCH);
        write(&data, "/opt/mio/gufo").unwrap();
        remove(&data).unwrap();
        assert!(data.join(ENTRY).exists() && icon.exists());
        std::fs::remove_dir_all(&data).unwrap();
    }
}
