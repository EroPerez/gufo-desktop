//! Saving results.

use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use base64::prelude::{BASE64_STANDARD, Engine};

/// Writes `data` (base64) as `name` in `folder`, numbering it rather than
/// replacing a file that is already there.
pub fn save(folder: &Path, name: &str, data: &str) -> Result<PathBuf, String> {
    let bytes = BASE64_STANDARD.decode(data).map_err(|e| e.to_string())?;
    let name = Path::new(name)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Nombre de archivo no válido")?;
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "bin"));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    for number in 1..1000 {
        let path = if number == 1 {
            folder.join(format!("{stem}.{extension}"))
        } else {
            folder.join(format!("{stem}-{number}.{extension}"))
        };
        match File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(&bytes).map_err(|e| e.to_string())?;
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("No se pudo guardar: {e}")),
        }
    }
    Err("Demasiados archivos con ese nombre".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_replaces_or_leaves_the_folder() {
        let folder = std::env::temp_dir().join(format!("gufo-save-{}", std::process::id()));
        let first = save(&folder, "a.wav", "aGk=").unwrap();
        let second = save(&folder, "../../a.wav", "aG8=").unwrap();
        assert_eq!(first, folder.join("a.wav"));
        assert_eq!(second, folder.join("a-2.wav"));
        assert_eq!(std::fs::read(&first).unwrap(), b"hi");
        assert!(save(&folder, "..", "aGk=").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
