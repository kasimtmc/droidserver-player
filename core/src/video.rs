//! DroidServer'ın video hizmeti için istemci. İki yol:
//! - API anahtarı: `<api>/_video/...?key=…`; sunucu yanıttaki adreslere de anahtarı ekler, oynatıcıya doğrudan verilir.
//! - Herkese açık adres: `/v/<belirteç>/...`, anahtarsız; kalınan yer cihazın `client` kimliğiyle.
//!
//! Dönüştürme yoktur: dosya ya da hazır HLS (`type: hls`, `.m3u8`) olduğu gibi oynatılır.

use crate::error::{Error, Result};
use crate::http::{Http, Request};
use crate::server::{ServerConfig, VideoAccess};
use crate::url;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Folder {
    pub name: String,
    /// `apiKey` ya da `link`.
    pub access: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    File,
    Hls,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Subtitle {
    pub lang: Option<String>,
    /// Tam adres (WebVTT; `.srt` sunucuda çevrilir).
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VideoItem {
    pub name: String,
    /// Klasöre göre yol (kalınan yerin anahtarı).
    pub path: String,
    #[serde(rename = "type")]
    pub kind: ItemKind,
    #[serde(default)]
    pub size: u64,
    /// Saniye (bilinmiyorsa 0).
    #[serde(default)]
    pub duration: u32,
    pub modified: Option<String>,
    /// Tam adres (oynatıcıya verilir).
    pub url: String,
    #[serde(default)]
    pub subtitles: Vec<Subtitle>,
    /// Kalınan yer (saniye).
    pub position: Option<u32>,
    #[serde(default)]
    pub watched: bool,
}

/// Bir klasörün bir dizini: alt dizinler ve videolar.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Listing {
    pub folder: String,
    pub path: String,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub items: Vec<VideoItem>,
}

/// İzlemeye devam et listesinin öğesi.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ContinueEntry {
    pub folder: String,
    pub updated: Option<String>,
    pub item: VideoItem,
}

pub struct VideoClient {
    http: Arc<dyn Http>,
    origin: String,
    api: String,
    access: VideoAccess,
}

impl VideoClient {
    pub fn new(http: Arc<dyn Http>, config: &ServerConfig) -> Result<Self> {
        let access = config.video.clone().ok_or_else(|| Error::Config("Video erişimi ayarlanmadı".into()))?;
        Ok(VideoClient { http, origin: config.origin.clone(), api: format!("{}/_video", config.api()), access })
    }

    /// Herkese açık adresin klasörü tek klasördür; adı listede bilinir. Anahtarla bütün klasörler.
    pub fn folders(&self) -> Result<Vec<Folder>> {
        match &self.access {
            VideoAccess::Key { key } => self
                .http
                .send(Request::get(format!("{}/folders?{}", self.api, url::query([("key", key.clone())]))))?
                .ok()?
                .json(),
            VideoAccess::Link { .. } => {
                let l = self.listing(None, "")?;
                Ok(vec![Folder { name: l.folder, access: "link".into() }])
            }
        }
    }

    /// [`folder`] içinde [`path`] dizini ([`folder`] herkese açık adreste yok sayılır).
    pub fn listing(&self, folder: Option<&str>, path: &str) -> Result<Listing> {
        let u = match &self.access {
            VideoAccess::Key { key } => {
                let folder = folder.ok_or_else(|| Error::Config("Klasör gerekli".into()))?;
                format!(
                    "{}/folders/{}/items?{}",
                    self.api,
                    url::encode(folder),
                    url::query([("path", path.into()), ("key", key.clone())])
                )
            }
            VideoAccess::Link { token, client } => {
                format!(
                    "{}/v/{token}/_items?{}",
                    self.origin,
                    url::query([("path", path.into()), ("client", client.clone())])
                )
            }
        };
        let mut l: Listing = self.http.send(Request::get(u))?.ok()?.json()?;
        for i in &mut l.items {
            self.absolute(i);
        }
        Ok(l)
    }

    pub fn continue_watching(&self) -> Result<Vec<ContinueEntry>> {
        let u = match &self.access {
            VideoAccess::Key { key } => format!("{}/continue?{}", self.api, url::query([("key", key.clone())])),
            VideoAccess::Link { token, client } => {
                format!("{}/v/{token}/_continue?{}", self.origin, url::query([("client", client.clone())]))
            }
        };
        let mut list: Vec<ContinueEntry> = self.http.send(Request::get(u))?.ok()?.json()?;
        for e in &mut list {
            self.absolute(&mut e.item);
        }
        Ok(list)
    }

    /// Kalınan yeri kaydeder (saniye).
    pub fn save_progress(&self, folder: &str, path: &str, position: u32, duration: Option<u32>) -> Result<()> {
        let request = match &self.access {
            VideoAccess::Key { key } => {
                let mut body = json!({ "folder": folder, "path": path, "position": position });
                if let Some(d) = duration.filter(|d| *d > 0) {
                    body["duration"] = d.into();
                }
                let mut r = Request::put_json(format!("{}/progress", self.api), &body);
                r.headers.push(("Authorization".into(), format!("Bearer {key}")));
                r
            }
            VideoAccess::Link { token, client } => {
                let mut body = json!({ "client": client, "path": path, "position": position });
                if let Some(d) = duration.filter(|d| *d > 0) {
                    body["duration"] = d.into();
                }
                Request::put_json(format!("{}/v/{token}/_progress", self.origin), &body)
            }
        };
        self.http.send(request)?.ok().map(|_| ())
    }

    fn absolute(&self, i: &mut VideoItem) {
        i.url = url::resolve(&self.origin, &i.url);
        for s in &mut i.subtitles {
            s.url = url::resolve(&self.origin, &s.url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Method, Response};
    use std::sync::Mutex;

    struct Fake {
        reply: (u16, String),
        seen: Mutex<Vec<Request>>,
    }

    impl Http for Fake {
        fn send(&self, r: Request) -> Result<Response> {
            self.seen.lock().unwrap().push(r);
            Ok(Response { status: self.reply.0, body: self.reply.1.clone().into_bytes() })
        }
    }

    fn client(access: VideoAccess, status: u16, body: &str) -> (VideoClient, Arc<Fake>) {
        let fake = Arc::new(Fake { reply: (status, body.into()), seen: Mutex::new(Vec::new()) });
        let mut cfg = ServerConfig::new("http://h:8080").unwrap();
        cfg.video = Some(access);
        (VideoClient::new(fake.clone(), &cfg).unwrap(), fake)
    }

    const ITEMS: &str = r#"{"folder":"Filmler","path":"Diziler","folders":["Sezon 01"],"items":[
        {"name":"Film.mp4","path":"Diziler/Film.mp4","type":"file","size":1000,"duration":5400,"modified":"2026-12-01T00:00:00Z",
         "url":"/api/_video/folders/Filmler/files/Diziler/Film.mp4?key=k%201",
         "subtitles":[{"lang":"tr","url":"/api/_video/folders/Filmler/files/Diziler/Film.tr.srt?format=vtt&key=k%201"}],
         "position":600,"watched":false},
        {"name":"Konser","path":"Konser","type":"hls","size":0,"duration":0,"url":"/api/_video/folders/Filmler/files/Konser/master.m3u8?key=k%201","subtitles":[]}]}"#;

    #[test]
    fn anahtarla_liste() {
        let (c, fake) = client(VideoAccess::Key { key: "k 1".into() }, 200, ITEMS);
        let l = c.listing(Some("Filmler"), "Diziler").unwrap();
        assert_eq!(
            fake.seen.lock().unwrap()[0].url,
            "http://h:8080/api/_video/folders/Filmler/items?path=Diziler&key=k%201"
        );
        assert_eq!(l.folders, ["Sezon 01"]);
        let f = &l.items[0];
        assert_eq!((f.kind, f.duration, f.position, f.watched), (ItemKind::File, 5400, Some(600), false));
        assert_eq!(f.url, "http://h:8080/api/_video/folders/Filmler/files/Diziler/Film.mp4?key=k%201");
        assert_eq!(
            f.subtitles[0].url,
            "http://h:8080/api/_video/folders/Filmler/files/Diziler/Film.tr.srt?format=vtt&key=k%201"
        );
        assert_eq!((l.items[1].kind, l.items[1].position), (ItemKind::Hls, None));
        assert!(c.listing(None, "").is_err());
    }

    #[test]
    fn herkese_acik_adres() {
        let (c, fake) = client(
            VideoAccess::Link { token: "tok".into(), client: "player-1".into() },
            200,
            r#"{"folder":"Aile","path":"","items":[
            {"name":"a.mp4","path":"a.mp4","type":"file","url":"/v/tok/a.mp4","subtitles":[]}]}"#,
        );
        let f = c.folders().unwrap();
        assert_eq!(f[0].name, "Aile");
        assert_eq!(fake.seen.lock().unwrap()[0].url, "http://h:8080/v/tok/_items?path=&client=player-1");
        let l = c.listing(Some("yok sayılır"), "").unwrap();
        assert_eq!(l.items[0].url, "http://h:8080/v/tok/a.mp4");
    }

    #[test]
    fn kalinan_yer() {
        let (c, fake) = client(VideoAccess::Key { key: "k".into() }, 204, "");
        c.save_progress("Filmler", "a.mp4", 61, Some(5400)).unwrap();
        let r = fake.seen.lock().unwrap()[0].clone();
        assert_eq!((r.method, r.url.as_str()), (Method::Put, "http://h:8080/api/_video/progress"));
        assert!(r.headers.contains(&("Authorization".into(), "Bearer k".into())));
        let body: serde_json::Value = serde_json::from_slice(&r.body.unwrap()).unwrap();
        assert_eq!(body, json!({"folder":"Filmler","path":"a.mp4","position":61,"duration":5400}));

        let (c, fake) = client(VideoAccess::Link { token: "tok".into(), client: "p".into() }, 204, "");
        c.save_progress("Aile", "a.mp4", 10, None).unwrap();
        let r = fake.seen.lock().unwrap()[0].clone();
        assert_eq!(r.url, "http://h:8080/v/tok/_progress");
        let body: serde_json::Value = serde_json::from_slice(&r.body.unwrap()).unwrap();
        assert_eq!(body, json!({"client":"p","path":"a.mp4","position":10}));
    }

    #[test]
    fn devam_ve_hata() {
        let (c, _) = client(
            VideoAccess::Key { key: "k".into() },
            200,
            r#"[{"folder":"Filmler","updated":"2026-12-01T00:00:00Z",
            "item":{"name":"a.mp4","path":"a.mp4","type":"file","url":"/api/_video/folders/Filmler/files/a.mp4?key=k","position":30}}]"#,
        );
        let l = c.continue_watching().unwrap();
        assert_eq!(l[0].item.url, "http://h:8080/api/_video/folders/Filmler/files/a.mp4?key=k");
        let (c, _) =
            client(VideoAccess::Key { key: "k".into() }, 401, r#"{"status":401,"message":"API anahtarı gerekli"}"#);
        let e = c.folders().unwrap_err();
        assert!(e.is_auth());
        assert_eq!(e.to_string(), "API anahtarı gerekli (HTTP 401)");
    }
}
