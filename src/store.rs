//! Uygulamanın kalıcı verisi: ayarlar (`settings.json`), çalma kuyruğu (`queue.json`), indirmeler (`downloads/`).
//! Android'de uygulamanın kendi klasörü (KompozR çalışma klasörünü oraya kurar), masaüstünde XDG veri klasörü.

use droidserver_player_core::queue::Queue;
use droidserver_player_core::server::ServerConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = if cfg!(target_os = "android") {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        } else {
            let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
            let base = if cfg!(windows) {
                var("APPDATA")
            } else if cfg!(target_os = "macos") {
                var("HOME").map(|h| h.join("Library/Application Support"))
            } else {
                var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
            };
            base.unwrap_or_else(|| PathBuf::from(".")).join("droidserver-player")
        };
        let _ = std::fs::create_dir_all(&dir);
        dir
    })
    .clone()
}

fn read<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    std::fs::read(data_dir().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Atomik yazar; parola ve anahtar içerdiği için masaüstünde yalnızca kullanıcıya açık.
fn write<T: Serialize>(name: &str, value: &T) {
    let dir = data_dir();
    let tmp = dir.join(format!("{name}.tmp"));
    let Ok(bytes) = serde_json::to_vec_pretty(value) else { return };
    if std::fs::write(&tmp, bytes).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(tmp, dir.join(name));
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Settings {
    pub server: Option<ServerConfig>,
}

impl Settings {
    pub fn load() -> Self {
        read("settings.json")
    }

    pub fn save(&self) {
        write("settings.json", self)
    }
}

pub fn load_queue() -> Queue {
    read("queue.json")
}

pub fn save_queue(q: &Queue) {
    write("queue.json", q)
}
