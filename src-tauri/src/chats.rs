//! Saved conversations: one JSON file each, in the app's data folder.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, PartialEq, Serialize)]
pub struct Summary {
    pub id: String,
    pub title: String,
    /// Milliseconds since 1970.
    pub updated: u64,
}

fn file(folder: &Path, id: &str) -> Result<PathBuf, String> {
    let plain = !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !plain {
        return Err("Conversación no válida".into());
    }
    Ok(folder.join(format!("{id}.json")))
}

/// The most recent first. Files it cannot read are left out, not deleted.
pub fn list(folder: &Path) -> Result<Vec<Summary>, String> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("No se pudo leer el historial: {e}")),
    };
    let mut chats: Vec<Summary> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let id = path
                .file_name()?
                .to_str()?
                .strip_suffix(".json")?
                .to_string();
            let chat: Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
            let updated = path.metadata().ok()?.modified().ok()?;
            Some(Summary {
                id,
                title: chat["title"].as_str()?.to_string(),
                updated: updated.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64,
            })
        })
        .collect();
    chats.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
    Ok(chats)
}

pub fn load(folder: &Path, id: &str) -> Result<Value, String> {
    let bytes = std::fs::read(file(folder, id)?)
        .map_err(|e| format!("No se pudo abrir la conversación: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Conversación dañada: {e}"))
}

pub fn save(folder: &Path, id: &str, chat: &Value) -> Result<(), String> {
    let path = file(folder, id)?;
    let fail = |e: std::io::Error| format!("No se pudo guardar la conversación: {e}");
    std::fs::create_dir_all(folder).map_err(fail)?;
    // Written aside first, so that an interrupted save keeps the old one.
    let new = path.with_extension("new");
    std::fs::write(&new, chat.to_string()).map_err(fail)?;
    std::fs::rename(&new, &path).map_err(fail)
}

pub fn delete(folder: &Path, id: &str) -> Result<(), String> {
    match std::fs::remove_file(file(folder, id)?) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(format!("No se pudo borrar la conversación: {e}"))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn saves_lists_and_deletes() {
        let folder = std::env::temp_dir().join(format!("gufo-chats-{}", std::process::id()));
        assert_eq!(list(&folder).unwrap(), []);
        save(&folder, "a-1", &json!({ "title": "Uno", "turns": [] })).unwrap();
        save(&folder, "a-1", &json!({ "title": "Dos", "turns": [] })).unwrap();
        std::fs::write(folder.join("roto.json"), "{").unwrap();
        let chats = list(&folder).unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].title, "Dos");
        assert_eq!(load(&folder, "a-1").unwrap()["title"], "Dos");
        for bad in ["", "../a", "a/b", "a.json"] {
            assert!(save(&folder, bad, &json!({})).is_err(), "{bad}");
        }
        delete(&folder, "a-1").unwrap();
        delete(&folder, "a-1").unwrap();
        assert_eq!(list(&folder).unwrap(), []);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
