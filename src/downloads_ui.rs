//! İndirmeler: arka planda sırayla indiren iş ve indirilenler ekranı.

use crate::ui::{Bar, io, slot};
use crate::{Ctx, Screen};
use droidserver_player_core::downloads::{Download, DownloadKind};
use droidserver_player_core::subsonic::Song;
use droidserver_player_core::video::VideoItem;
use kompoz::prelude::*;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Süren indirme: anahtar, inen, toplam (iş parçacığından yazılır, arayüz okur).
#[derive(Default)]
pub struct Progress {
    pub current: Mutex<Option<(String, u64, Option<u64>)>>,
    pub cancel: AtomicBool,
}

fn size_text(b: u64) -> String {
    match b {
        b if b >= 1 << 30 => format!("{:.1} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b => format!("{} KB", b / 1024),
    }
}

/// Bekleyenleri sırayla indirir; hata alanı o oturumda atlar.
#[kompozable]
pub fn DownloadWorker(ctx: Ctx) {
    let c1 = ctx.clone();
    LaunchedEffect(Rc::as_ptr(&ctx.session) as usize, {
        let ctx = c1.clone();
        loop {
            let failed = ctx.failed.get();
            let next = {
                let d = ctx.session.downloads.lock().unwrap();
                d.pending().into_iter().find(|e| !failed.iter().any(|(k, _)| *k == e.key)).cloned()
            };
            let Some(entry) = next else {
                delay(1000).await;
                continue;
            };
            let Some(url) = ctx.session.download_url(&entry.key, &entry.meta) else {
                let mut f = failed.clone();
                f.push((entry.key.clone(), "Hizmet ayarlı değil".into()));
                ctx.failed.set(f);
                continue;
            };
            let (downloads, http, progress, key) =
                (ctx.session.downloads.clone(), ctx.session.http.clone(), ctx.progress.clone(), entry.key.clone());
            progress.cancel.store(false, Ordering::SeqCst);
            *progress.current.lock().unwrap() = Some((key.clone(), 0, None));
            let result = io(move || {
                let part = downloads.lock().unwrap().part_path(&key);
                let Some(part) = part else { return Ok(()) };
                let p2 = progress.clone();
                let k2 = key.clone();
                let size = droidserver_player_core::downloads::Downloads::fetch(
                    &*http,
                    &url,
                    &part,
                    &mut |done, total| *p2.current.lock().unwrap() = Some((k2.clone(), done, total)),
                    &|| progress.cancel.load(Ordering::SeqCst),
                )?;
                let mut d = downloads.lock().unwrap();
                // İndirilirken silindiyse bırak.
                if d.get(&key).is_none() {
                    let _ = std::fs::remove_file(&part);
                    return Ok(());
                }
                d.finish(&key, size)
            })
            .await;
            *ctx.progress.current.lock().unwrap() = None;
            if let Err(e) = result {
                let still = ctx.session.downloads.lock().unwrap().get(&entry.key).is_some();
                if still {
                    let mut f = ctx.failed.get();
                    f.push((entry.key.clone(), e.to_string()));
                    ctx.failed.set(f);
                }
            }
            ctx.downloads_changed();
        }
    });
    // İlerlemeyi yarım saniyede bir ekrana taşır.
    let c2 = ctx.clone();
    LaunchedEffect((), {
        let ctx = c2.clone();
        loop {
            delay(500).await;
            let now = ctx.progress.current.lock().unwrap().clone();
            if now != ctx.progress_ui.get() {
                ctx.progress_ui.set(now);
            }
        }
    });
}

#[kompozable]
pub fn DownloadsScreen(ctx: Ctx) {
    let _ = ctx.downloads_version.get();
    let (entries, used) = {
        let d = ctx.session.downloads.lock().unwrap();
        (d.entries().to_vec(), d.used_bytes())
    };
    let progress = ctx.progress_ui.get();
    let failed = ctx.failed.get();
    Column(
        content = {
            Bar("İndirilenler".to_string(), None, || {});
            if entries.is_empty() {
                Text(
                    "İndirilen bir şey yok. Albümlerde, çalma listelerinde ve videolarda İndir düğmesiyle çevrimdışı için indirebilirsiniz.",
                    modifier = Modifier.padding(24.dp()),
                );
                return;
            }
            Text(
                format!("{} öğe · {}", entries.len(), size_text(used)),
                modifier = Modifier.padding_hv(16.dp(), 8.dp()),
            );
            let ctx = ctx.clone();
            let all = entries.clone();
            LazyColumn(
                content = |list: &mut LazyListScope| {
                    let (ctx, all, progress, failed) = (ctx.clone(), all.clone(), progress.clone(), failed.clone());
                    list.items_list(
                        entries.clone(),
                        item_content = move |e: &Download| {
                            let (ctx, e, all) = (ctx.clone(), e.clone(), all.clone());
                            let status = if e.done {
                                size_text(e.size)
                            } else if let Some((_, done, total)) = progress.clone().filter(|(k, ..)| *k == e.key) {
                                match total {
                                    Some(t) if t > 0 => format!("İndiriliyor %{}", done * 100 / t),
                                    _ => format!("İndiriliyor {}", size_text(done)),
                                }
                            } else if let Some((_, m)) = failed.iter().find(|(k, _)| *k == e.key) {
                                format!("Hata: {m}")
                            } else {
                                "Sırada".to_string()
                            };
                            let line = [e.subtitle.clone(), Some(status)]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(" · ");
                            let kind = e.kind;
                            let (c2, k2) = (ctx.clone(), e.key.clone());
                            ListItem(
                                headline_content =
                                    { Text(e.title.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis) },
                                supporting_content =
                                    slot(kompozable_lambda!(move || Text(line.clone(), max_lines = 2))),
                                leading_content = slot(kompozable_lambda!(move || {
                                    if kind == DownloadKind::Song {
                                        VectorIcon(Icons::Filled::MusicNote(), None)
                                    } else {
                                        VectorIcon(Icons::Filled::Movie(), None)
                                    }
                                })),
                                trailing_content = slot(kompozable_lambda!(move || {
                                    let (ctx, key) = (c2.clone(), k2.clone());
                                    IconButton(
                                        on_click = {
                                            if ctx
                                                .progress
                                                .current
                                                .lock()
                                                .unwrap()
                                                .as_ref()
                                                .is_some_and(|(k, ..)| *k == key)
                                            {
                                                ctx.progress.cancel.store(true, Ordering::SeqCst);
                                            }
                                            let _ = ctx.session.downloads.lock().unwrap().remove(&key);
                                            ctx.failed
                                                .set(ctx.failed.get().into_iter().filter(|(k, _)| *k != key).collect());
                                            ctx.downloads_changed();
                                        },
                                        content = { VectorIcon(Icons::Filled::Delete(), Some("Sil".to_string())) },
                                    )
                                })),
                                modifier = Modifier.clickable(on_click = { open(&ctx, &all, &e) }),
                            );
                        },
                    );
                },
            );
        },
    );
}

/// İndirileni açar: şarkıysa indirilmiş bütün şarkılar ondan başlayarak çalar.
fn open(ctx: &Ctx, all: &[Download], e: &Download) {
    if !e.done {
        return;
    }
    match e.kind {
        DownloadKind::Song => {
            let songs: Vec<(String, Song)> = all
                .iter()
                .filter(|d| d.done && d.kind == DownloadKind::Song)
                .filter_map(|d| Some((d.key.clone(), serde_json::from_value::<Song>(d.meta.clone()).ok()?)))
                .collect();
            let start = songs.iter().position(|(k, _)| *k == e.key).unwrap_or(0);
            let songs: Vec<Song> = songs.into_iter().map(|(_, s)| s).collect();
            ctx.player.play(&ctx.session, &songs, start);
            ctx.nav.push(Screen::NowPlaying);
        }
        DownloadKind::Video => {
            let folder = e.meta.get("folder").and_then(|f| f.as_str()).unwrap_or_default().to_string();
            if let Some(item) = e.meta.get("item").and_then(|i| serde_json::from_value::<VideoItem>(i.clone()).ok()) {
                ctx.nav.push(Screen::VideoPlay { folder, item });
            }
        }
    }
}

pub type SharedProgress = Arc<Progress>;
