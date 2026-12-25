//! An AppImage points `LD_LIBRARY_PATH`, `PATH`, `PYTHONHOME` and more into
//! itself. The programs of this computer must not inherit that: its older
//! libraries break them, as `crun` with the bundled `libseccomp`.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// Gives `command` the environment the app was opened from.
pub fn restore(command: &mut Command) {
    let Some(appdir) = std::env::var_os("APPDIR").filter(|d| !d.is_empty()) else {
        return;
    };
    for (name, value) in changes(Path::new(&appdir), std::env::vars_os()) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// The variables to set, or with no value to remove.
fn changes(
    appdir: &Path,
    vars: impl Iterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, Option<OsString>)> {
    // Set by the AppImage itself, with no path to tell them apart.
    const OWN: [&str; 6] = [
        "APPDIR",
        "APPIMAGE",
        "ARGV0",
        "OWD",
        "GTK_THEME",
        "GST_REGISTRY_REUSE_PLUGIN_SCANNER",
    ];
    vars.filter_map(|(name, value)| {
        if OWN.iter().any(|own| name == OsStr::new(own)) {
            return Some((name, None));
        }
        let parts: Vec<_> = std::env::split_paths(&value).collect();
        let kept: Vec<_> = parts.iter().filter(|p| !p.starts_with(appdir)).collect();
        if kept.len() == parts.len() {
            return None;
        }
        // An empty entry, left by a trailing «:», means the current folder.
        let kept: Vec<_> = kept
            .into_iter()
            .filter(|p| !p.as_os_str().is_empty())
            .collect();
        let value = std::env::join_paths(kept).ok().filter(|v| !v.is_empty());
        Some((name, value))
    })
    .collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn leaves_only_what_was_there_before_the_appimage() {
        let vars = [
            ("LD_LIBRARY_PATH", "/tmp/app/usr/lib/:/opt/lib:"),
            ("PYTHONHOME", "/tmp/app/usr/"),
            ("APPIMAGE", "/home/a/Gufo.AppImage"),
            ("HOME", "/home/a"),
        ];
        let vars = vars.into_iter().map(|(n, v)| (n.into(), v.into()));
        assert_eq!(
            changes(Path::new("/tmp/app"), vars),
            [
                ("LD_LIBRARY_PATH".into(), Some("/opt/lib".into())),
                ("PYTHONHOME".into(), None),
                ("APPIMAGE".into(), None),
            ]
        );
    }
}
