//! Çevrimdışı indirmeler: şarkılar ve videolar uygulamanın kendi klasörüne iner (`<klasör>/files/`), dizin
//! `<klasör>/index.json`'da. İnen dosya önce `.part`, tamamlanınca asıl adına geçer; yarıda kalan indirme kaldığı
//! yerden sürer. Anlık akışın önbelleği oynatıcınındır (KompozR `CacheConfig`); burada yalnızca kullanıcının seçtikleri.

use crate::error::{Error, Result};
use crate::http::Http;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadKind {
    Song,
    Video,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// `song:<id>` ya da `video:<klasör>/<yol>` ([`song_key`], [`video_key`]).
    pub key: String,
    pub kind: DownloadKind,
    pub title: String,
    /// Sanatçı / klasör: listede ikinci satır.
    pub subtitle: Option<String>,
    /// `files/` içindeki ad.
    pub file: String,
    /// Bayt (bitince).
    pub size: u64,
    pub done: bool,
    /// Çevrimdışıyken gösterim için öğenin kendisi (QueueItem, VideoItem …).
    #[serde(default)]
    pub meta: serde_json::Value,
}

pub fn song_key(id: &str) -> String {
    format!("song:{id}")
}

pub fn video_key(folder: &str, path: &str) -> String {
    format!("video:{folder}/{path}")
}

pub struct Downloads {
    dir: PathBuf,
    entries: Vec<Download>,
}

fn io(e: std::io::Error) -> Error {
    Error::Config(format!("İndirme klasörüne yazılamadı: {e}"))
}

impl Downloads {
    /// Klasörü açar (yoksa oluşturur). Dosyası kaybolan tamamlanmış indirmeler dizinden düşer.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir.join("files")).map_err(io)?;
        let entries: Vec<Download> = match std::fs::read(dir.join("index.json")) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        let mut d = Downloads { dir: dir.to_owned(), entries };
        let before = d.entries.len();
        let files = d.dir.join("files");
        d.entries.retain(|e| !e.done || files.join(&e.file).exists());
        if d.entries.len() != before {
            d.save()?;
        }
        Ok(d)
    }

    pub fn entries(&self) -> &[Download] {
        &self.entries
    }

    pub fn get(&self, key: &str) -> Option<&Download> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// Tamamlanmış indirmenin dosyası (oynatıcıya `file://` olarak verilir).
    pub fn local_path(&self, key: &str) -> Option<PathBuf> {
        self.get(key).filter(|e| e.done).map(|e| self.dir.join("files").join(&e.file))
    }

    /// Yarım dosyanın yolu.
    pub fn part_path(&self, key: &str) -> Option<PathBuf> {
        self.get(key).map(|e| self.dir.join("files").join(format!("{}.part", e.file)))
    }

    /// İndirmeyi sıraya ekler (zaten varsa dokunmaz). [`ext`]: dosya uzantısı (`mp3`, `mp4`).
    pub fn add(
        &mut self,
        key: &str,
        kind: DownloadKind,
        title: &str,
        subtitle: Option<&str>,
        ext: &str,
        meta: serde_json::Value,
    ) -> Result<()> {
        if self.get(key).is_some() {
            return Ok(());
        }
        let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>().to_lowercase();
        let hash = format!("{:x}", Md5::digest(key));
        let file = if ext.is_empty() { hash } else { format!("{hash}.{ext}") };
        self.entries.push(Download {
            key: key.into(),
            kind,
            title: title.into(),
            subtitle: subtitle.map(Into::into),
            file,
            size: 0,
            done: false,
            meta,
        });
        self.save()
    }

    /// Bekleyenler (eklenme sırasıyla).
    pub fn pending(&self) -> Vec<&Download> {
        self.entries.iter().filter(|e| !e.done).collect()
    }

    /// İndirir ve bitince tamamlanmış sayar. Uzun sürer: dizin kilidini tutmadan çağırmak için [`Downloads::fetch`]
    /// + [`Downloads::finish`] ayrı da kullanılabilir.
    pub fn run(
        &mut self,
        http: &dyn Http,
        key: &str,
        url: &str,
        progress: &mut dyn FnMut(u64, Option<u64>),
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        let part = self.part_path(key).ok_or_else(|| Error::Config(format!("İndirme yok: {key}")))?;
        let size = Self::fetch(http, url, &part, progress, cancel)?;
        self.finish(key, size)
    }

    /// Dosyayı [`part`]'a indirir (kilitsiz).
    pub fn fetch(
        http: &dyn Http,
        url: &str,
        part: &Path,
        progress: &mut dyn FnMut(u64, Option<u64>),
        cancel: &dyn Fn() -> bool,
    ) -> Result<u64> {
        http.download(url, part, progress, cancel)
    }

    /// `.part`'ı asıl adına taşır.
    pub fn finish(&mut self, key: &str, size: u64) -> Result<()> {
        let files = self.dir.join("files");
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.key == key)
            .ok_or_else(|| Error::Config(format!("İndirme yok: {key}")))?;
        std::fs::rename(files.join(format!("{}.part", e.file)), files.join(&e.file)).map_err(io)?;
        e.size = size;
        e.done = true;
        self.save()
    }

    /// İndirmeyi ve dosyalarını siler.
    pub fn remove(&mut self, key: &str) -> Result<()> {
        let Some(i) = self.entries.iter().position(|e| e.key == key) else { return Ok(()) };
        let e = self.entries.remove(i);
        let files = self.dir.join("files");
        for f in [files.join(&e.file), files.join(format!("{}.part", e.file))] {
            match std::fs::remove_file(f) {
                Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(io(err)),
                _ => {}
            }
        }
        self.save()
    }

    /// Tamamlanmış indirmelerin kapladığı alan.
    pub fn used_bytes(&self) -> u64 {
        self.entries.iter().filter(|e| e.done).map(|e| e.size).sum()
    }

    fn save(&self) -> Result<()> {
        let tmp = self.dir.join("index.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.entries)?).map_err(io)?;
        std::fs::rename(tmp, self.dir.join("index.json")).map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Request, Response};

    struct Fake(&'static [u8]);

    impl Http for Fake {
        fn send(&self, _: Request) -> Result<Response> {
            Ok(Response { status: 200, body: self.0.to_vec() })
        }
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dsp-downloads-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn indirme_ve_kalicilik() {
        let dir = temp("a");
        let mut d = Downloads::open(&dir).unwrap();
        let key = song_key("s1");
        d.add(&key, DownloadKind::Song, "Uzun İnce", Some("Aşık Veysel"), "mp3", serde_json::json!({"id": "s1"}))
            .unwrap();
        d.add(&key, DownloadKind::Song, "tekrar", None, "mp3", serde_json::Value::Null).unwrap();
        assert_eq!((d.entries().len(), d.pending().len(), d.local_path(&key)), (1, 1, None));
        let mut seen = Vec::new();
        d.run(&Fake(b"ses verisi"), &key, "http://h/rest/download", &mut |n, t| seen.push((n, t)), &|| false).unwrap();
        assert_eq!(seen, [(10, Some(10))]);
        let path = d.local_path(&key).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"ses verisi");
        assert!(path.to_string_lossy().ends_with(".mp3"));
        assert_eq!((d.used_bytes(), d.pending().len()), (10, 0));

        let again = Downloads::open(&dir).unwrap();
        assert_eq!(again.get(&key).unwrap().title, "Uzun İnce");
        assert!(again.local_path(&key).is_some());

        // Dosyası silinen tamamlanmış indirme açılışta düşer.
        std::fs::remove_file(&path).unwrap();
        assert!(Downloads::open(&dir).unwrap().entries().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn silme_ve_adlar() {
        let dir = temp("b");
        let mut d = Downloads::open(&dir).unwrap();
        let key = video_key("Filmler", "../../x.mp4");
        d.add(&key, DownloadKind::Video, "x", None, "../mp4", serde_json::Value::Null).unwrap();
        let file = &d.get(&key).unwrap().file;
        assert!(!file.contains('/') && file.ends_with(".mp4"), "ad anahtardan özetle, yol yok: {file}");
        std::fs::write(d.part_path(&key).unwrap(), b"yarim").unwrap();
        d.remove(&key).unwrap();
        assert!(d.entries().is_empty());
        assert_eq!(std::fs::read_dir(dir.join("files")).unwrap().count(), 0);
        d.remove("yok").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
