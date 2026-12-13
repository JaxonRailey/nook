use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub system_prompt: String,
    /// Whether other programs may use the HTTP API. When off the engine still runs for the chat,
    /// on a private port with a throw-away key.
    pub api_enabled: bool,
    pub port: u16,
    pub lan: bool,
    pub api_key: String,
    /// Pick the context size from the model and the free memory instead of using `ctx_size`.
    pub ctx_auto: bool,
    pub ctx_size: u32,
    /// -1 = let the engine decide
    pub gpu_layers: i32,
    /// empty = default folder inside the app data dir
    pub models_dir: String,
    /// auto | cpu | vulkan | cuda
    pub engine_variant: String,
    pub last_model: String,
    /// Show model makers' logos, fetched from Hugging Face.
    pub logos: bool,
    /// Name of the interface accent color.
    pub accent: String,
    /// Interface language: auto (follows the operating system) | it | en
    pub language: String,
    /// Owned by the UI: sampling parameters and discover filters.
    pub params: Value,
    pub filters: Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            api_enabled: true,
            port: 8080,
            lan: false,
            api_key: String::new(),
            ctx_auto: true,
            ctx_size: 8192,
            gpu_layers: -1,
            models_dir: String::new(),
            engine_variant: "auto".into(),
            last_model: String::new(),
            logos: true,
            accent: "violet".into(),
            language: "auto".into(),
            params: Value::Null,
            filters: Value::Null,
        }
    }
}

impl Settings {
    pub fn load(data_dir: &Path) -> Self {
        let mut settings: Self = fs::read(data_dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // The API always has a key (see `ensure_key`); first run and files from older versions get one here.
        if settings.ensure_key() {
            settings.save(data_dir).ok();
        }
        settings
    }

    /// Gives the API a random key when there is none. Returns true if it changed.
    pub fn ensure_key(&mut self) -> bool {
        if !self.api_key.trim().is_empty() {
            return false;
        }
        self.api_key = crate::engine::random_key();
        true
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        write_json(&data_dir.join("settings.json"), self)
    }

    pub fn models_dir(&self, data_dir: &Path) -> PathBuf {
        let custom = self.models_dir.trim();
        if custom.is_empty() {
            data_dir.join("models")
        } else {
            PathBuf::from(custom)
        }
    }
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

// ---- conversations: one JSON file each ----

#[derive(Serialize)]
pub struct ChatMeta {
    pub id: String,
    pub title: String,
    pub created: u64,
    pub updated: u64,
}

fn chat_path(data_dir: &Path, id: &str) -> Result<PathBuf, String> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !ok {
        return Err("invalid chat id".into());
    }
    Ok(data_dir.join("chats").join(format!("{id}.json")))
}

pub fn chats_list(data_dir: &Path) -> Vec<ChatMeta> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(data_dir.join("chats")) else {
        return out;
    };
    for entry in entries.flatten() {
        let Ok(bytes) = fs::read(entry.path()) else { continue };
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else { continue };
        let (Some(id), Some(title)) = (v["id"].as_str(), v["title"].as_str()) else { continue };
        let updated = v["updated"].as_u64().unwrap_or(0);
        out.push(ChatMeta {
            id: id.to_string(),
            title: title.to_string(),
            created: v["created"].as_u64().unwrap_or(updated),
            updated,
        });
    }
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    out
}

pub fn chat_load(data_dir: &Path, id: &str) -> Result<Value, String> {
    let bytes = fs::read(chat_path(data_dir, id)?).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

pub fn chat_save(data_dir: &Path, chat: &Value) -> Result<(), String> {
    let id = chat["id"].as_str().ok_or("missing chat id")?;
    write_json(&chat_path(data_dir, id)?, chat)
}

pub fn chat_rename(data_dir: &Path, id: &str, title: &str) -> Result<(), String> {
    let mut chat = chat_load(data_dir, id)?;
    chat["title"] = Value::String(title.trim().chars().take(120).collect());
    chat_save(data_dir, &chat)
}

pub fn chats_clear(data_dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(data_dir.join("chats")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn chat_delete(data_dir: &Path, id: &str) -> Result<(), String> {
    match fs::remove_file(chat_path(data_dir, id)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chat_history_round_trip() {
        let dir = std::env::temp_dir().join(format!("nook-chats-test-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        chat_save(&dir, &json!({"id": "a", "title": "First", "created": 10, "updated": 20, "messages": []})).unwrap();
        chat_save(&dir, &json!({"id": "b", "title": "Old format", "updated": 30, "messages": []})).unwrap();
        assert!(chat_save(&dir, &json!({"id": "../x", "title": "bad"})).is_err());

        let list = chats_list(&dir);
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!((list[1].created, list[1].updated), (10, 20));
        assert_eq!(list[0].created, 30, "chats saved before `created` existed fall back to `updated`");

        chat_rename(&dir, "a", "  Renamed  ").unwrap();
        let a = chat_load(&dir, "a").unwrap();
        assert_eq!(a["title"], "Renamed");
        assert_eq!(a["created"], 10);

        chat_delete(&dir, "b").unwrap();
        assert_eq!(chats_list(&dir).len(), 1);
        chats_clear(&dir).unwrap();
        assert!(chats_list(&dir).is_empty());
        chats_clear(&dir).unwrap();
        fs::remove_dir_all(&dir).ok();
    }
}
