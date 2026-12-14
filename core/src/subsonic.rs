//! DroidServer'ın müzik hizmeti için Subsonic istemcisi (sunucu kökünde `/rest`, JSON). Giriş her istekte yeni bir tuzla
//! `u` + `t` (md5(parola + tuz)) + `s`: parola ağda gitmez. Akış ve kapak adresleri de kimliği taşır; oynatıcıya ve
//! resim yükleyiciye doğrudan verilir.

use crate::error::{Error, Result};
use crate::http::{Http, Request};
use crate::server::MusicAccount;
use crate::url;
use md5::{Digest, Md5};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

const API_VERSION: &str = "1.16.1";
const CLIENT: &str = "DroidServerPlayer";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub album_count: u32,
    pub cover_art: Option<String>,
    pub starred: Option<String>,
    /// Yalnızca `getArtist`'te.
    #[serde(default, rename = "album")]
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: Option<String>,
    pub artist_id: Option<String>,
    pub cover_art: Option<String>,
    #[serde(default)]
    pub song_count: u32,
    /// Saniye.
    #[serde(default)]
    pub duration: u32,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub starred: Option<String>,
    /// Yalnızca `getAlbum`'da.
    #[serde(default, rename = "song")]
    pub songs: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist: Option<String>,
    pub artist_id: Option<String>,
    pub track: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub cover_art: Option<String>,
    pub size: Option<u64>,
    pub content_type: Option<String>,
    pub suffix: Option<String>,
    /// Saniye.
    #[serde(default)]
    pub duration: u32,
    pub bit_rate: Option<u32>,
    pub starred: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct SearchResult {
    #[serde(default, rename = "artist")]
    pub artists: Vec<Artist>,
    #[serde(default, rename = "album")]
    pub albums: Vec<Album>,
    #[serde(default, rename = "song")]
    pub songs: Vec<Song>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub song_count: u32,
    #[serde(default)]
    pub duration: u32,
    pub owner: Option<String>,
    pub cover_art: Option<String>,
    #[serde(default, rename = "entry")]
    pub songs: Vec<Song>,
}

/// Sunucudaki çalma kuyruğu (cihazlar arası): şarkılar, çalan ve konumu (milisaniye).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PlayQueue {
    #[serde(default, rename = "entry")]
    pub songs: Vec<Song>,
    pub current: Option<String>,
    #[serde(default)]
    pub position: u64,
    #[serde(rename = "changedBy")]
    pub changed_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LyricLine {
    /// Milisaniye; zamansız sözlerde yok.
    pub start: Option<u64>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Lyrics {
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub line: Vec<LyricLine>,
}

/// `getAlbumList2`'nin sıralamaları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumOrder {
    Newest,
    Recent,
    Frequent,
    Alphabetical,
    Starred,
    Random,
}

impl AlbumOrder {
    fn param(self) -> &'static str {
        match self {
            AlbumOrder::Newest => "newest",
            AlbumOrder::Recent => "recent",
            AlbumOrder::Frequent => "frequent",
            AlbumOrder::Alphabetical => "alphabeticalByName",
            AlbumOrder::Starred => "starred",
            AlbumOrder::Random => "random",
        }
    }
}

/// Yıldızlanacak öğe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StarTarget {
    Song(String),
    Album(String),
    Artist(String),
}

pub struct SubsonicClient {
    http: Arc<dyn Http>,
    base: String,
    account: MusicAccount,
}

impl SubsonicClient {
    /// [`origin`]: sunucunun kökü ([`crate::server::ServerConfig::origin`]); Subsonic API'si `<kök>/rest`.
    pub fn new(http: Arc<dyn Http>, origin: &str, account: MusicAccount) -> Self {
        SubsonicClient { http, base: format!("{}/rest", origin.trim_end_matches('/')), account }
    }

    /// Kimlik parametreleri (yeni tuzla).
    fn auth(&self) -> Vec<(&'static str, String)> {
        let mut salt = [0u8; 8];
        getrandom::fill(&mut salt).expect("rastgele sayı üreteci");
        let salt: String = salt.iter().map(|b| format!("{b:02x}")).collect();
        let token = format!("{:x}", Md5::digest(format!("{}{salt}", self.account.password)));
        vec![
            ("u", self.account.user.clone()),
            ("t", token),
            ("s", salt),
            ("v", API_VERSION.into()),
            ("c", CLIENT.into()),
        ]
    }

    /// `<base>/<method>?<kimlik>&<params>` (`f=json` yalnızca API çağrılarında).
    fn url(&self, method: &str, params: &[(&str, String)], json: bool) -> String {
        let mut q = self.auth();
        if json {
            q.push(("f", "json".into()));
        }
        let mut s = format!("{}/{method}?{}", self.base, url::query(q));
        if !params.is_empty() {
            s.push('&');
            s.push_str(&url::query(params.iter().map(|(k, v)| (*k, v.clone()))));
        }
        s
    }

    /// Çağrı: yanıtın `subsonic-response`'u; `failed` ise [`Error::Subsonic`].
    fn call(&self, method: &str, params: &[(&str, String)]) -> Result<Value> {
        let response = self.http.send(Request::get(self.url(method, params, true)))?;
        // Subsonic hataları 200 ile gelir; DroidServer'ın kendi hataları (örn. müzik kapalı: 404) HTTP koduyla.
        let response = response.ok()?;
        let mut v: Value = response.json()?;
        let r = v
            .get_mut("subsonic-response")
            .map(Value::take)
            .ok_or_else(|| Error::Format("subsonic-response yok".into()))?;
        if r.get("status").and_then(Value::as_str) != Some("ok") {
            let e = r.get("error");
            return Err(Error::Subsonic {
                code: e.and_then(|e| e.get("code")).and_then(Value::as_i64).unwrap_or(0) as i32,
                message: e
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("Subsonic hatası")
                    .to_owned(),
            });
        }
        Ok(r)
    }

    /// `r[key]`'i (yoksa `default`) çözer.
    fn field<T: DeserializeOwned>(r: &Value, key: &str) -> Result<T> {
        let v = r.get(key).ok_or_else(|| Error::Format(format!("{key} yok")))?;
        Ok(T::deserialize(v)?)
    }

    fn list<T: DeserializeOwned>(r: &Value, outer: &str, inner: &str) -> Result<Vec<T>> {
        match r.get(outer).and_then(|o| o.get(inner)) {
            None => Ok(Vec::new()),
            Some(v) => Ok(Vec::<T>::deserialize(v)?),
        }
    }

    /// Bağlantı ve giriş denetimi.
    pub fn ping(&self) -> Result<()> {
        self.call("ping", &[]).map(|_| ())
    }

    /// Bütün sanatçılar (ad sırasıyla, dizin harflerinden düzleştirilmiş).
    pub fn artists(&self) -> Result<Vec<Artist>> {
        let r = self.call("getArtists", &[])?;
        let mut out = Vec::new();
        if let Some(index) = r.get("artists").and_then(|a| a.get("index")).and_then(Value::as_array) {
            for i in index {
                if let Some(a) = i.get("artist") {
                    out.extend(Vec::<Artist>::deserialize(a)?);
                }
            }
        }
        Ok(out)
    }

    /// Sanatçı ve albümleri.
    pub fn artist(&self, id: &str) -> Result<Artist> {
        Self::field(&self.call("getArtist", &[("id", id.into())])?, "artist")
    }

    /// Albüm ve şarkıları.
    pub fn album(&self, id: &str) -> Result<Album> {
        Self::field(&self.call("getAlbum", &[("id", id.into())])?, "album")
    }

    pub fn albums(&self, order: AlbumOrder, size: u32, offset: u32) -> Result<Vec<Album>> {
        let r = self.call(
            "getAlbumList2",
            &[("type", order.param().into()), ("size", size.to_string()), ("offset", offset.to_string())],
        )?;
        Self::list(&r, "albumList2", "album")
    }

    pub fn search(&self, query: &str, count: u32) -> Result<SearchResult> {
        let n = count.to_string();
        let r = self.call(
            "search3",
            &[("query", query.into()), ("artistCount", n.clone()), ("albumCount", n.clone()), ("songCount", n)],
        )?;
        Ok(r.get("searchResult3").map(SearchResult::deserialize).transpose()?.unwrap_or_default())
    }

    pub fn random_songs(&self, size: u32) -> Result<Vec<Song>> {
        Self::list(&self.call("getRandomSongs", &[("size", size.to_string())])?, "randomSongs", "song")
    }

    pub fn starred(&self) -> Result<SearchResult> {
        let r = self.call("getStarred2", &[])?;
        Ok(r.get("starred2").map(SearchResult::deserialize).transpose()?.unwrap_or_default())
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        Self::list(&self.call("getPlaylists", &[])?, "playlists", "playlist")
    }

    pub fn playlist(&self, id: &str) -> Result<Playlist> {
        Self::field(&self.call("getPlaylist", &[("id", id.into())])?, "playlist")
    }

    pub fn star(&self, target: &StarTarget, on: bool) -> Result<()> {
        let p = match target {
            StarTarget::Song(id) => ("id", id.clone()),
            StarTarget::Album(id) => ("albumId", id.clone()),
            StarTarget::Artist(id) => ("artistId", id.clone()),
        };
        self.call(if on { "star" } else { "unstar" }, &[p]).map(|_| ())
    }

    /// Dinlendi ([`submission`]) ya da şu an çalıyor bildirimi.
    pub fn scrobble(&self, id: &str, submission: bool) -> Result<()> {
        self.call("scrobble", &[("id", id.into()), ("submission", submission.to_string())]).map(|_| ())
    }

    /// Sunucudaki kuyruk; hiç kaydedilmemişse boş.
    pub fn play_queue(&self) -> Result<PlayQueue> {
        let r = self.call("getPlayQueue", &[])?;
        Ok(r.get("playQueue").map(PlayQueue::deserialize).transpose()?.unwrap_or_default())
    }

    /// Kuyruğu kaydeder ([`position_ms`] çalanın konumu).
    pub fn save_play_queue(&self, ids: &[String], current: Option<&str>, position_ms: u64) -> Result<()> {
        let mut p: Vec<(&str, String)> = ids.iter().map(|id| ("id", id.clone())).collect();
        if let Some(c) = current {
            p.push(("current", c.into()));
            p.push(("position", position_ms.to_string()));
        }
        self.call("savePlayQueue", &p).map(|_| ())
    }

    /// Şarkının sözleri (OpenSubsonic `getLyricsBySongId`); yoksa `None`.
    pub fn lyrics(&self, id: &str) -> Result<Option<Lyrics>> {
        let r = self.call("getLyricsBySongId", &[("id", id.into())])?;
        // Zamanlı olan yeğlenir.
        let mut list: Vec<Lyrics> = Self::list(&r, "lyricsList", "structuredLyrics")?;
        let i = list.iter().position(|l| l.synced).unwrap_or(0);
        Ok((i < list.len()).then(|| list.swap_remove(i)))
    }

    /// Oynatıcıya verilecek akış adresi (dönüştürme yok: dosyanın kendisi).
    pub fn stream_url(&self, id: &str) -> String {
        self.url("stream", &[("id", id.into())], false)
    }

    /// İndirme adresi (çevrimdışı için; dosyanın kendisi).
    pub fn download_url(&self, id: &str) -> String {
        self.url("download", &[("id", id.into())], false)
    }

    /// Kapak resmi adresi ([`size`] piksel; yoksa özgün boyut).
    pub fn cover_url(&self, cover_art: &str, size: Option<u32>) -> String {
        let mut p = vec![("id", cover_art.to_owned())];
        if let Some(s) = size {
            p.push(("size", s.to_string()));
        }
        self.url("getCoverArt", &p, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Method, Response};
    use std::sync::Mutex;

    /// İstenen yöntem adına göre hazır yanıt veren, istekleri kaydeden sahte istemci.
    struct Fake {
        replies: Vec<(&'static str, u16, &'static str)>,
        seen: Mutex<Vec<Request>>,
    }

    impl Http for Fake {
        fn send(&self, r: Request) -> Result<Response> {
            let method = r.url.split("/rest/").nth(1).unwrap().split('?').next().unwrap().to_owned();
            self.seen.lock().unwrap().push(r);
            let (_, status, body) = self.replies.iter().find(|(m, ..)| *m == method).expect("beklenmeyen yöntem");
            Ok(Response { status: *status, body: body.as_bytes().to_vec() })
        }
    }

    fn client(replies: Vec<(&'static str, u16, &'static str)>) -> (SubsonicClient, Arc<Fake>) {
        let fake = Arc::new(Fake { replies, seen: Mutex::new(Vec::new()) });
        let c = SubsonicClient::new(
            fake.clone(),
            "http://h:8080",
            MusicAccount { user: "ali".into(), password: "gizli".into() },
        );
        (c, fake)
    }

    fn query(url: &str) -> Vec<(String, String)> {
        url.split_once('?')
            .unwrap()
            .1
            .split('&')
            .map(|kv| {
                let (k, v) = kv.split_once('=').unwrap();
                (k.to_owned(), v.to_owned())
            })
            .collect()
    }

    #[test]
    fn kimlik_ve_tuz() {
        let (c, fake) = client(vec![("ping", 200, r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#)]);
        c.ping().unwrap();
        c.ping().unwrap();
        let seen = fake.seen.lock().unwrap();
        assert!(seen[0].url.starts_with("http://h:8080/rest/ping?"));
        assert_eq!(seen[0].method, Method::Get);
        let q = query(&seen[0].url);
        let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap();
        assert_eq!(get("u"), "ali");
        assert_eq!(get("f"), "json");
        assert_eq!(get("t"), format!("{:x}", Md5::digest(format!("gizli{}", get("s")))));
        assert!(!seen[0].url.contains("gizli"), "parola adreste gitmez");
        assert_ne!(query(&seen[1].url), q, "her istekte yeni tuz");
    }

    #[test]
    fn hatalar() {
        let (c, _) = client(vec![
            (
                "ping",
                200,
                r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":40,"message":"Wrong username or password"}}}"#,
            ),
            ("getAlbum", 404, r#"{"status":404,"message":"Müzik kapalı"}"#),
        ]);
        let e = c.ping().unwrap_err();
        assert!(e.is_auth());
        assert_eq!(e, Error::Subsonic { code: 40, message: "Wrong username or password".into() });
        assert_eq!(c.album("x").unwrap_err(), Error::Http { status: 404, message: Some("Müzik kapalı".into()) });
    }

    #[test]
    fn sanatcilar_albumler_sarkilar() {
        let (c, _) = client(vec![
            (
                "getArtists",
                200,
                r#"{"subsonic-response":{"status":"ok","artists":{"ignoredArticles":"The","index":[
                {"name":"A","artist":[{"id":"ar1","name":"Aşık Veysel","albumCount":2,"coverArt":"al1"}]},
                {"name":"B","artist":[{"id":"ar2","name":"Barış Manço","albumCount":1}]}]}}}"#,
            ),
            (
                "getAlbum",
                200,
                r#"{"subsonic-response":{"status":"ok","album":{"id":"al1","name":"Uzun İnce","artist":"Aşık Veysel",
                "artistId":"ar1","coverArt":"al1","songCount":2,"duration":400,"year":1970,"song":[
                {"id":"s1","title":"Uzun İnce Bir Yoldayım","album":"Uzun İnce","albumId":"al1","track":1,"duration":200,
                 "suffix":"mp3","contentType":"audio/mpeg","bitRate":320,"size":8000000,"type":"music","isVideo":false},
                {"id":"s2","title":"Dostlar Beni Hatırlasın","track":2,"duration":200,"starred":"2026-12-01T10:00:00Z"}]}}}"#,
            ),
            ("getAlbumList2", 200, r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[]}}}"#),
            (
                "search3",
                200,
                r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":[{"id":"s1","title":"Uzun"}]}}}"#,
            ),
        ]);
        let a = c.artists().unwrap();
        assert_eq!(a.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Aşık Veysel", "Barış Manço"]);
        assert_eq!(a[0].cover_art.as_deref(), Some("al1"));
        let al = c.album("al1").unwrap();
        assert_eq!(al.songs.len(), 2);
        assert_eq!(al.songs[0].bit_rate, Some(320));
        assert!(al.songs[1].starred.is_some());
        assert!(c.albums(AlbumOrder::Newest, 20, 0).unwrap().is_empty());
        let s = c.search("uzun", 20).unwrap();
        assert_eq!((s.artists.len(), s.albums.len(), s.songs.len()), (0, 0, 1));
    }

    #[test]
    fn kuyruk() {
        let (c, fake) = client(vec![
            (
                "getPlayQueue",
                200,
                r#"{"subsonic-response":{"status":"ok","playQueue":{"current":"s2","position":61000,"changedBy":"DSub",
                "entry":[{"id":"s1","title":"A"},{"id":"s2","title":"B"}]}}}"#,
            ),
            ("savePlayQueue", 200, r#"{"subsonic-response":{"status":"ok"}}"#),
        ]);
        let q = c.play_queue().unwrap();
        assert_eq!((q.current.as_deref(), q.position, q.songs.len()), (Some("s2"), 61000, 2));
        c.save_play_queue(&["s1".into(), "s2".into()], Some("s2"), 5000).unwrap();
        let url = fake.seen.lock().unwrap().last().unwrap().url.clone();
        assert!(url.ends_with("&id=s1&id=s2&current=s2&position=5000"), "{url}");
    }

    #[test]
    fn bos_kuyruk_ve_sozler() {
        let (c, _) = client(vec![
            ("getPlayQueue", 200, r#"{"subsonic-response":{"status":"ok"}}"#),
            (
                "getLyricsBySongId",
                200,
                r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
                {"lang":"xxx","synced":false,"line":[{"value":"düz"}]},
                {"lang":"xxx","synced":true,"line":[{"start":1000,"value":"bir"},{"start":2500,"value":"iki"}]}]}}}"#,
            ),
        ]);
        assert_eq!(c.play_queue().unwrap(), PlayQueue::default());
        let l = c.lyrics("s1").unwrap().unwrap();
        assert!(l.synced);
        assert_eq!(l.line[1].start, Some(2500));
    }

    #[test]
    fn adresler() {
        let (c, _) = client(vec![]);
        let s = c.stream_url("s 1");
        assert!(s.starts_with("http://h:8080/rest/stream?u=ali&t="));
        assert!(s.ends_with("&id=s%201") && !s.contains("f=json"));
        assert!(c.cover_url("al1", Some(300)).ends_with("&id=al1&size=300"));
    }
}
