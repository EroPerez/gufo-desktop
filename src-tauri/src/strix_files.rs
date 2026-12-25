//! The configuration files of strix-serve that are meant to be edited by hand,
//! here or over SSH.

use serde::Deserialize;

use crate::process::Invocation;

/// Larger than any of these files, and small enough to travel as an argument.
const MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigFile {
    Gufo,
    Halogen,
    Profiles,
}

impl ConfigFile {
    /// Below the folder strix-serve keeps everything in.
    fn path(self) -> &'static str {
        match self {
            Self::Gufo => "engines/gufo/config",
            Self::Halogen => "engines/halogen/config",
            Self::Profiles => "state/profiles",
        }
    }
}

/// Finds the folder the way strix-serve does.
const ROOT: &str = r#"root=${STRIX_SERVE_HOME:-${STRIX_SERVE_DIR:-$HOME/.strix-serve}}
file=$root/$1
"#;
const READ: &str = r#"if [ -e "$file" ]; then cat "$file"; fi"#;
/// Replaces the file at once, keeping its permissions; a new one is private,
/// as these can hold keys.
const WRITE: &str = r#"set -e
umask 077
mkdir -p "$(dirname "$file")"
if [ -e "$file" ]; then cp -p "$file" "$file.new"; fi
printf %s "$2" > "$file.new"
mv "$file.new" "$file""#;

fn shell(script: &str, arguments: &[&str]) -> Invocation {
    let mut argv = vec![
        "sh".into(),
        "-c".into(),
        format!("{ROOT}{script}"),
        "sh".into(),
    ];
    argv.extend(arguments.iter().map(|a| a.to_string()));
    Invocation {
        argv,
        env: Vec::new(),
    }
}

pub fn read(file: ConfigFile) -> Invocation {
    shell(READ, &[file.path()])
}

pub fn write(file: ConfigFile, content: &str) -> Result<Invocation, String> {
    if content.len() > MAX_BYTES {
        return Err("El fichero es demasiado grande".into());
    }
    if content.contains('\0') {
        return Err("El fichero no puede llevar caracteres nulos".into());
    }
    // strix-serve reads line by line.
    let mut content = content.replace("\r\n", "\n");
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    Ok(shell(WRITE, &[file.path(), &content]))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn run(invocation: &Invocation, home: &std::path::Path) -> String {
        let output = std::process::Command::new(&invocation.argv[0])
            .args(&invocation.argv[1..])
            .env("STRIX_SERVE_HOME", home)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn writes_and_reads_back_without_running_anything() {
        let home = std::env::temp_dir().join(format!("gufo-strix-{}", std::process::id()));
        assert_eq!(run(&read(ConfigFile::Gufo), &home), "");
        let text = "# nota\r\nA=\"$(touch x)\" `y` '%s' \\n";
        run(&write(ConfigFile::Gufo, text).unwrap(), &home);
        let file = home.join("engines/gufo/config");
        assert_eq!(
            run(&read(ConfigFile::Gufo), &home),
            "# nota\nA=\"$(touch x)\" `y` '%s' \\n\n"
        );
        let mode = || std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(), 0o600);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        run(&write(ConfigFile::Gufo, "").unwrap(), &home);
        assert_eq!(mode(), 0o644);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        assert!(write(ConfigFile::Profiles, &"x".repeat(MAX_BYTES + 1)).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
