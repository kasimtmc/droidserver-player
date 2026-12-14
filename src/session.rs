//! Bağlı sunucunun istemcileri ve indirmeler: ayar değişince yeniden kurulur.

use crate::store::data_dir;
use droidserver_player_core::downloads::{DownloadKind, Downloads, song_key, video_key};
use droidserver_player_core::http::{Http, Request, UreqHttp};
use droidserver_player_core::server::ServerConfig;
use droidserver_player_core::subsonic::{Song, SubsonicClient};
use droidserver_player_core::video::{ItemKind, VideoClient, VideoItem};
use std::sync::{Arc, Mutex};

pub struct Session {
    pub config: ServerConfig,
    pub http: Arc<dyn Http>,
    pub music: Option<Arc<SubsonicClient>>,
    pub video: Option<Arc<VideoClient>>,
    pub downloads: Arc<Mutex<Downloads>>,
}

impl Session {
    pub fn new(config: ServerConfig) -> Session {
        let http: Arc<dyn Http> = Arc::new(UreqHttp::new());
        let music = config.music.clone().map(|m| Arc::new(SubsonicClient::new(http.clone(), &config.origin, m)));
        let video = VideoClient::new(http.clone(), &config).ok().map(Arc::new);
        let dir = data_dir().join("downloads");
        let downloads = Downloads::open(&dir).unwrap_or_else(|e| {
            eprintln!("indirmeler açılamadı: {e}");
            Downloads::open(&std::env::temp_dir().join("droidserver-player-downloads")).expect("geçici indirme klasörü")
        });
        Session { config, http, music, video, downloads: Arc::new(Mutex::new(downloads)) }
    }

    /// Şarkının çalınacak adresi: indirildiyse dosya, değilse akış.
    pub fn song_uri(&self, id: &str) -> Option<String> {
        if let Some(p) = self.downloads.lock().unwrap().local_path(&song_key(id)) {
            return Some(p.to_string_lossy().into_owned());
        }
        self.music.as_ref().map(|m| m.stream_url(id))
    }

    pub fn cover_url(&self, cover: Option<&str>, size: u32) -> Option<String> {
        Some(self.music.as_ref()?.cover_url(cover?, Some(size)))
    }

    /// Videonun oynatılacak adresi: indirildiyse dosya.
    pub fn video_uri(&self, folder: &str, item: &VideoItem) -> String {
        match self.downloads.lock().unwrap().local_path(&video_key(folder, &item.path)) {
            Some(p) => p.to_string_lossy().into_owned(),
            None => item.url.clone(),
        }
    }

    pub fn download_songs(&self, songs: &[Song]) {
        let mut d = self.downloads.lock().unwrap();
        for s in songs {
            let meta = serde_json::to_value(droidserver_player_core::queue::QueueItem::from(s)).unwrap_or_default();
            let _ = d.add(
                &song_key(&s.id),
                DownloadKind::Song,
                &s.title,
                s.artist.as_deref(),
                s.suffix.as_deref().unwrap_or("mp3"),
                meta,
            );
        }
    }

    pub fn download_video(&self, folder: &str, item: &VideoItem) {
        if item.kind == ItemKind::Hls {
            return;
        }
        let ext = item.name.rsplit_once('.').map(|(_, e)| e).unwrap_or("mp4");
        let meta = serde_json::json!({ "folder": folder, "item": video_item_json(item) });
        let _ = self.downloads.lock().unwrap().add(
            &video_key(folder, &item.path),
            DownloadKind::Video,
            &item.name,
            Some(folder),
            ext,
            meta,
        );
    }

    /// İndirmenin sunucudaki adresi.
    pub fn download_url(&self, key: &str, meta: &serde_json::Value) -> Option<String> {
        if let Some(id) = key.strip_prefix("song:") {
            return Some(self.music.as_ref()?.download_url(id));
        }
        meta.get("item")?.get("url")?.as_str().map(String::from)
    }
}

/// İndirmenin dizininde saklanan video (çevrimdışı gösterim için).
fn video_item_json(i: &VideoItem) -> serde_json::Value {
    serde_json::json!({
        "name": i.name, "path": i.path, "type": if i.kind == ItemKind::Hls { "hls" } else { "file" }, "size": i.size,
        "duration": i.duration, "url": i.url, "subtitles": i.subtitles.iter().map(|s| serde_json::json!({"lang": s.lang, "url": s.url})).collect::<Vec<_>>(),
    })
}

/// KompozR (v0.2.0) Android'de medya modüllerinin HTTP istemcisini kurmuyor (Linux, macOS ve Windows kuruyor); o
/// olmadan harici alt yazı dosyaları indirilmez, alt yazı görünmez. Kurulu değilse bizimkini verir.
/// KompozR'a bildirildi (14 Aralık 2026); düzeltilmiş sürüme geçince bu kaldırılır.
pub fn install_media_http() {
    if kompoz::media_engine::media_http_client().is_none() {
        kompoz::media_engine::set_media_http_client(Some(media_get));
    }
}

fn media_get(url: &str) -> Option<Vec<u8>> {
    static HTTP: std::sync::OnceLock<UreqHttp> = std::sync::OnceLock::new();
    let response = HTTP.get_or_init(UreqHttp::new).send(Request::get(url)).ok()?;
    response.ok().ok().map(|r| r.body)
}
