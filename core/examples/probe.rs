//! Gerçek bir DroidServer'a karşı deneme: `DS_ORIGIN=http://… DS_VIDEO_KEY=… cargo run -p droidserver-player-core
//! --example probe` (müzik için `DS_MUSIC_USER`, `DS_MUSIC_PASSWORD`). Anahtar ve parola yazdırılmaz.

use droidserver_player_core::http::UreqHttp;
use droidserver_player_core::server::{MusicAccount, ServerConfig, VideoAccess};
use droidserver_player_core::subsonic::{AlbumOrder, SubsonicClient};
use droidserver_player_core::video::VideoClient;
use std::sync::Arc;

fn main() {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut cfg = ServerConfig::new(&env("DS_ORIGIN").expect("DS_ORIGIN")).unwrap();
    let http = Arc::new(UreqHttp::new());
    if let Some(key) = env("DS_VIDEO_KEY") {
        cfg.video = Some(VideoAccess::Key { key });
        let v = VideoClient::new(http.clone(), &cfg).unwrap();
        match v.folders() {
            Err(e) => println!("video: {e}"),
            Ok(folders) => {
                println!("video klasörleri: {:?}", folders.iter().map(|f| (&f.name, &f.access)).collect::<Vec<_>>());
                for f in folders.iter().take(2) {
                    // Kök ve ilk alt klasör.
                    let mut path = String::new();
                    for _ in 0..2 {
                        match v.listing(Some(&f.name), &path) {
                            Ok(l) => {
                                println!(
                                    "  {}/{path}: {} alt klasör, {} video; ilk: {:?}",
                                    f.name,
                                    l.folders.len(),
                                    l.items.len(),
                                    l.items.first().map(|i| (
                                        &i.name,
                                        i.kind,
                                        i.duration,
                                        i.position,
                                        i.subtitles.len()
                                    ))
                                );
                                let Some(sub) = l.folders.first() else { break };
                                path = if path.is_empty() { sub.clone() } else { format!("{path}/{sub}") };
                            }
                            Err(e) => {
                                println!("  {}: {e}", f.name);
                                break;
                            }
                        }
                    }
                }
                println!("izlemeye devam: {:?}", v.continue_watching().map(|l| l.len()));
                // İndirme ve kaldığı yerden devam: ilk videoyu indir, yarıya kırp, yeniden indir.
                if let Ok(c) = v.continue_watching()
                    && let Some(e) = c.first()
                {
                    use droidserver_player_core::http::Http;
                    let dest = std::env::temp_dir().join("dsp-probe.part");
                    let _ = std::fs::remove_file(&dest);
                    let full = http.download(&e.item.url, &dest, &mut |_, _| {}, &|| false);
                    let whole = std::fs::read(&dest).unwrap_or_default();
                    let half = whole.len() / 2;
                    std::fs::write(&dest, &whole[..half]).unwrap();
                    let mut calls = Vec::new();
                    let resumed = http.download(&e.item.url, &dest, &mut |n, t| calls.push((n, t)), &|| false);
                    let same = std::fs::read(&dest).unwrap_or_default() == whole;
                    println!(
                        "indirme: {full:?}; yarıdan devam: {resumed:?}, ilk ilerleme {:?}, aynı dosya: {same}",
                        calls.first()
                    );
                    let _ = std::fs::remove_file(&dest);
                }
            }
        }
    }
    if let (Some(user), Some(password)) = (env("DS_MUSIC_USER"), env("DS_MUSIC_PASSWORD")) {
        let s = SubsonicClient::new(http, &cfg.origin, MusicAccount { user, password });
        println!("müzik ping: {:?}", s.ping().map_err(|e| e.to_string()));
        println!("sanatçı: {:?}", s.artists().map(|a| a.len()));
        println!(
            "yeni albümler: {:?}",
            s.albums(AlbumOrder::Newest, 5, 0).map(|a| a.into_iter().map(|a| a.name).collect::<Vec<_>>())
        );
    }
}
