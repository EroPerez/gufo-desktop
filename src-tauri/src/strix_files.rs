//! The configuration files of strix-serve that are meant to be edited by hand,
//! here or over SSH.

use serde::Deserialize;

use crate::process::Invocation;

/// Larger than any of these files.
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
/// Takes on stdin the content the editor read, `$2` bytes long (empty to
/// overwrite whatever is there), then the new one, `$3` bytes. Replaces the file
/// at once through a temporary of its own, keeping its permissions; a new one is
/// private, as these can hold keys. Prints `conflict` if the file changed.
const WRITE: &str = r#"set -e
umask 077
mkdir -p "$(dirname "$file")"
new= old=
trap 'rm -f "$new" "$old"' EXIT
new=$(mktemp "$file.XXXXXX")
old=$(mktemp "$file.XXXXXX")
take() { if [ "$1" -gt 0 ]; then dd bs=1 count="$1" 2>/dev/null; fi; }
if [ -n "$2" ]; then take "$2" > "$old"; fi
if [ -e "$file" ]; then cp -p "$file" "$new"; fi
take "$3" > "$new"
# A connection that dropped must not leave half a file.
[ "$(wc -c < "$new")" -eq "$3" ]
if [ -n "$2" ]; then
  current=$file
  [ -e "$file" ] || current=/dev/null
  if ! cmp -s "$current" "$old"; then echo conflict; exit 0; fi
fi
mv "$new" "$file""#;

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

/// The command and its stdin. `expected` is what the file held when read; the
/// write is refused if it no longer does.
pub fn write(
    file: ConfigFile,
    content: &str,
    expected: Option<&str>,
) -> Result<(Invocation, Vec<u8>), String> {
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
    let expected_length = expected.map_or(String::new(), |e| e.len().to_string());
    let invocation = shell(
        WRITE,
        &[file.path(), &expected_length, &content.len().to_string()],
    );
    let mut input = expected.unwrap_or_default().as_bytes().to_vec();
    input.extend_from_slice(content.as_bytes());
    Ok((invocation, input))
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

    fn save(content: &str, expected: Option<&str>, home: &std::path::Path) -> String {
        use std::io::Write;
        let (invocation, input) = write(ConfigFile::Gufo, content, expected).unwrap();
        assert!(!invocation.argv.iter().any(|a| a.contains("nota")));
        let mut child = std::process::Command::new(&invocation.argv[0])
            .args(&invocation.argv[1..])
            .env("STRIX_SERVE_HOME", home)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn writes_and_reads_back_without_running_anything() {
        let home = std::env::temp_dir().join(format!("gufo-strix-{}", std::process::id()));
        assert_eq!(run(&read(ConfigFile::Gufo), &home), "");
        let text = "# nota\r\nA=\"$(touch x)\" `y` '%s' \\n";
        assert_eq!(save(text, Some(""), &home), "");
        let file = home.join("engines/gufo/config");
        assert_eq!(
            run(&read(ConfigFile::Gufo), &home),
            "# nota\nA=\"$(touch x)\" `y` '%s' \\n\n"
        );
        let mode = || std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(), 0o600);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        // Changed since it was read: left as it is.
        assert_eq!(save("B=1", Some("otro"), &home), "conflict\n");
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .starts_with("# nota")
        );
        let now = run(&read(ConfigFile::Gufo), &home);
        assert_eq!(save("B=1", Some(&now), &home), "");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "B=1\n");
        assert_eq!(save("", None, &home), "");
        assert_eq!(mode(), 0o644);
        assert_eq!(
            std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
            1
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        assert!(write(ConfigFile::Profiles, &"x".repeat(MAX_BYTES + 1), None).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
