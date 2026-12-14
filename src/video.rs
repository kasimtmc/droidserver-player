//! Video ekranları: klasörler ve izlemeye devam, klasör içeriği, oynatıcı (kalınan yerden, alt yazılarla).

use crate::ui::{Bar, Load, Loaded, duration_text, io, slot};
use crate::{Ctx, Screen};
use droidserver_player_core::downloads::video_key;
use droidserver_player_core::progress::{Reporter, resume_from};
use droidserver_player_core::video::{ContinueEntry, Folder, ItemKind, Listing, VideoItem};
use kompoz::prelude::*;
use std::rc::Rc;

#[kompozable]
pub fn VideoHome(ctx: Ctx) {
    let Some(video) = ctx.session.video.clone() else {
        Column(
            content = {
                Bar("Video".to_string(), None, || {});
                Box(
                    modifier = Modifier.fill_max_size().padding(24.dp()),
                    content_alignment = Alignment::Center,
                    content = {
                        Text(
                            "Video erişimi ayarlanmadı. Ayarlar'dan bir API anahtarı ya da herkese açık adres ekleyin.",
                        )
                    },
                );
            },
        );
        return;
    };
    let mut attempt = remember(mutable_state_of(0));
    // İkisi birlikte gösterilir (liste sonradan kaymasın).
    let mut data = remember(mutable_state_of(Load::<(Vec<Folder>, Vec<ContinueEntry>)>::Loading));
    let refresh = ctx.video_refresh.get();
    LaunchedEffect((attempt, refresh), {
        let v = video.clone();
        data = io(move || Ok((v.folders()?, v.continue_watching().unwrap_or_default()))).await.into();
    });
    Column(
        content = {
            Bar("Video".to_string(), None, || {});
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |(folders, cont): (Vec<Folder>, Vec<ContinueEntry>)| {
                    let ctx = ctx.clone();
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            if !cont.is_empty() {
                                list.item(
                                    content = {
                                        Text(
                                            "İzlemeye devam",
                                            style = MaterialTheme::typography().title_small,
                                            modifier = Modifier.padding_hv(16.dp(), 8.dp()),
                                        );
                                    },
                                );
                                let ctx = ctx.clone();
                                list.items_list(
                                    cont.clone(),
                                    item_content = move |e: &ContinueEntry| {
                                        VideoRow(ctx.clone(), e.folder.clone(), e.item.clone(), true);
                                    },
                                );
                                list.item(
                                    content = {
                                        Text(
                                            "Klasörler",
                                            style = MaterialTheme::typography().title_small,
                                            modifier = Modifier.padding_hv(16.dp(), 8.dp()),
                                        );
                                    },
                                );
                            }
                            let ctx = ctx.clone();
                            list.items_list(
                                folders.clone(),
                                item_content = move |f: &Folder| {
                                    let nav = ctx.nav.clone();
                                    let name = f.name.clone();
                                    ListItem(
                                        headline_content = { Text(name.clone()) },
                                        leading_content = slot(kompozable_lambda!(|| VectorIcon(
                                            Icons::Filled::VideoLibrary(),
                                            None
                                        ))),
                                        modifier = Modifier.clickable(
                                            on_click = {
                                                nav.push(Screen::VideoDir { folder: name.clone(), path: String::new() })
                                            },
                                        ),
                                    );
                                },
                            );
                        },
                    );
                },
            );
        },
    );
}

/// Video satırı: süre, kalınan yer çubuğu, izlendi işareti; indirme düğmesi.
#[kompozable]
fn VideoRow(ctx: Ctx, folder: String, item: VideoItem, show_folder: bool) {
    let nav = ctx.nav.clone();
    let key = video_key(&folder, &item.path);
    let state = ctx.download_state(&key);
    let mut line = Vec::new();
    if show_folder {
        line.push(folder.clone());
    }
    if item.duration > 0 {
        line.push(duration_text(item.duration));
    }
    if item.watched {
        line.push("izlendi".into());
    } else if let Some(p) = item.position.filter(|p| *p > 0) {
        line.push(format!("{} kaldı", duration_text(item.duration.saturating_sub(p))));
    }
    let line = line.join(" · ");
    let progress = match (item.position, item.duration) {
        (Some(p), d) if d > 0 && !item.watched && p > 0 => Some(p as f32 / d as f32),
        _ => None,
    };
    let (c2, f2, i2) = (ctx.clone(), folder.clone(), item.clone());
    let hls = item.kind == ItemKind::Hls;
    let (f1, i1) = (folder.clone(), item.clone());
    ListItem(
        headline_content = { Text(item.name.clone(), max_lines = 2, overflow = TextOverflow::Ellipsis) },
        supporting_content = slot(kompozable_lambda!(move || {
            Column(
                content = {
                    Text(line.clone(), max_lines = 1);
                    if let Some(p) = progress {
                        LinearProgressIndicator(
                            progress = move || p,
                            modifier = Modifier.fill_max_width().padding_hv(0.dp(), 4.dp()),
                        );
                    }
                },
            );
        })),
        leading_content = slot(kompozable_lambda!(move || {
            if item.watched {
                VectorIcon(Icons::Filled::CheckCircle(), Some("İzlendi".to_string()));
            } else {
                VectorIcon(Icons::Filled::Movie(), None);
            }
        })),
        trailing_content = slot(kompozable_lambda!(move || {
            let (ctx, folder, item) = (c2.clone(), f2.clone(), i2.clone());
            if hls {
                return;
            }
            match state {
                Some(true) => VectorIcon(Icons::Filled::DownloadDone(), Some("İndirildi".to_string())),
                Some(false) => VectorIcon(Icons::Filled::Downloading(), Some("İndiriliyor".to_string())),
                None => IconButton(
                    on_click = {
                        ctx.session.download_video(&folder, &item);
                        ctx.downloads_changed();
                    },
                    content = { VectorIcon(Icons::Filled::Download(), Some("İndir".to_string())) },
                ),
            }
        })),
        modifier =
            Modifier.clickable(on_click = { nav.push(Screen::VideoPlay { folder: f1.clone(), item: i1.clone() }) }),
    );
}

#[kompozable]
pub fn VideoDirScreen(ctx: Ctx, folder: String, path: String) {
    let video = ctx.session.video.clone().expect("video");
    let mut attempt = remember(mutable_state_of(0));
    let key = format!("{folder}/{path}");
    let mut data = remember_keyed(key.clone(), mutable_state_of(Load::<Listing>::Loading));
    // Oynatıcıdan dönünce kalınan yerler yenilensin.
    let refresh = ctx.video_refresh.get();
    LaunchedEffect((key.clone(), attempt, refresh), {
        let (v, f, p) = (video.clone(), folder.clone(), path.clone());
        data = io(move || v.listing(Some(&f), &p)).await.into();
    });
    let title = if path.is_empty() { folder.clone() } else { path.rsplit('/').next().unwrap_or(&path).to_string() };
    Column(
        content = {
            Bar(title.clone(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            let folder = folder.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |l: Listing| {
                    let (ctx, folder) = (ctx.clone(), folder.clone());
                    if l.folders.is_empty() && l.items.is_empty() {
                        Text("Bu klasörde video yok", modifier = Modifier.padding(24.dp()));
                    }
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            {
                                let (ctx, folder, base) = (ctx.clone(), folder.clone(), l.path.clone());
                                list.items_list(
                                    l.folders.clone(),
                                    item_content = move |name: &String| {
                                        let name = name.clone();
                                        let nav = ctx.nav.clone();
                                        let path =
                                            if base.is_empty() { name.clone() } else { format!("{base}/{name}") };
                                        let folder = folder.clone();
                                        ListItem(
                                            headline_content = { Text(name.clone()) },
                                            leading_content =
                                                slot(kompozable_lambda!(|| VectorIcon(Icons::Filled::Folder(), None))),
                                            modifier = Modifier.clickable(
                                                on_click = {
                                                    nav.push(Screen::VideoDir {
                                                        folder: folder.clone(),
                                                        path: path.clone(),
                                                    })
                                                },
                                            ),
                                        );
                                    },
                                );
                            }
                            let (ctx, folder) = (ctx.clone(), folder.clone());
                            list.items_list(
                                l.items.clone(),
                                item_content =
                                    move |i: &VideoItem| VideoRow(ctx.clone(), folder.clone(), i.clone(), false),
                            );
                        },
                    );
                },
            );
        },
    );
}

/// Oynatıcı: kalınan yerden başlar, konumu sunucuya yazar; dokununca denetimler.
#[kompozable]
pub fn VideoPlayScreen(ctx: Ctx, folder: String, item: VideoItem) {
    let player = remember_video_player_state();
    let uri = ctx.session.video_uri(&folder, &item);
    let start = resume_from(item.position, item.duration, item.watched);
    let reporter = remember(|| Rc::new(std::cell::RefCell::new(Reporter::default())));
    let mut controls = remember(mutable_state_of(true));
    let mut sub_index = remember(mutable_state_of(0usize));
    let music = ctx.player.playback.clone();
    // Aç, alt yazıları ekle, kalınan yere git.
    let (p1, it1, uri1) = (player.clone(), item.clone(), uri.clone());
    LaunchedEffect(uri.clone(), {
        if music.is_playing() {
            music.pause();
        }
        let p = p1.clone();
        let tracks: Vec<SubtitleTrack> = it1
            .subtitles
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let lang = s.lang.clone().unwrap_or_default();
                let label = if lang.is_empty() { format!("Alt yazı {}", i + 1) } else { lang.to_uppercase() };
                SubtitleTrack { label, language: lang, src: s.url.clone() }
            })
            .collect();
        for t in &tracks {
            p.available_subtitle_tracks().add(t.clone());
        }
        p.open_uri(uri1.clone());
        if let Some(first) = tracks.first() {
            p.select_subtitle_track(Some(first.clone()));
            sub_index = 1;
        }
        if start > 0 {
            for _ in 0..100 {
                if p.has_media() && p.duration() > 0.0 {
                    p.playback().seek_to_millis(start as i64 * 1000);
                    break;
                }
                delay(100).await;
            }
        }
    });
    // Konum: oynarken 15 sn'de bir, duraklayınca hemen.
    let (p2, r2, v2, f2, path2) =
        (player.clone(), reporter.clone(), ctx.session.video.clone(), folder.clone(), item.path.clone());
    LaunchedEffect((), {
        let mut was_playing = false;
        let mut now = 0u64;
        loop {
            delay(1000).await;
            now += 1;
            if p2.error().is_some() || !p2.has_media() {
                continue;
            }
            let playing = p2.is_playing();
            let pos = p2.current_time() as u32;
            let dur = p2.duration() as u32;
            let send = if playing {
                r2.borrow_mut().tick(pos, now)
            } else if was_playing {
                r2.borrow_mut().flush(pos, now)
            } else {
                None
            };
            was_playing = playing;
            if let (Some(pos), Some(v)) = (send, v2.clone()) {
                let (f, path) = (f2.clone(), path2.clone());
                let _ = io(move || v.save_progress(&f, &path, pos, Some(dur))).await;
            }
        }
    });
    // Ekrandan çıkınca son konum (ayrı iş parçacığında; ekran beklemez).
    let (p3, r3, v3, f3, path3, refresh) = (
        player.clone(),
        reporter.clone(),
        ctx.session.video.clone(),
        folder.clone(),
        item.path.clone(),
        ctx.video_refresh.clone(),
    );
    DisposableEffect((), move || {
        let (p, r, v, f, path, refresh) =
            (p3.clone(), r3.clone(), v3.clone(), f3.clone(), path3.clone(), refresh.clone());
        on_dispose(move || {
            if p.error().is_some() || !p.has_media() {
                refresh.set(refresh.get() + 1);
                return;
            }
            let pos = p.current_time() as u32;
            let dur = p.duration() as u32;
            if let (Some(pos), Some(v)) = (r.borrow_mut().flush(pos, u64::MAX), v.clone()) {
                let (f, path) = (f.clone(), path.clone());
                std::thread::spawn(move || {
                    let _ = v.save_progress(&f, &path, pos, Some(dur));
                });
            }
            refresh.set(refresh.get() + 1);
        })
    });
    let nav = ctx.nav.clone();
    let p = player.clone();
    let subs = item.subtitles.len();
    Box(
        modifier = Modifier
            .fill_max_size()
            .background(Color::Black)
            .keep_screen_on()
            .hide_system_bars()
            .clickable(on_click = controls = !controls),
        content = {
            VideoPlayerSurface(p.clone(), modifier = Modifier.fill_max_size());
            if p.is_loading() {
                Box(
                    modifier = Modifier.fill_max_size(),
                    content_alignment = Alignment::Center,
                    content = {
                        IndeterminateCircularProgressIndicator();
                    },
                );
            }
            if let Some(e) = p.error() {
                Box(
                    modifier = Modifier.fill_max_size().padding(24.dp()),
                    content_alignment = Alignment::Center,
                    content = {
                        Text(format!("Oynatılamadı: {}", e.message()), color = Color::White);
                    },
                );
            }
            if controls {
                VideoControls(
                    p.clone(),
                    item.name.clone(),
                    subs,
                    sub_index,
                    {
                        let nav = nav.clone();
                        move || nav.pop()
                    },
                    {
                        let p = p.clone();
                        let item = item.clone();
                        move || {
                            // Kapalı → 1. → 2. … → kapalı
                            let next = (sub_index + 1) % (subs + 1);
                            sub_index = next;
                            let tracks: Vec<SubtitleTrack> =
                                kompoz::kt::KtList::to_list(&p.available_subtitle_tracks());
                            let _ = &item;
                            p.select_subtitle_track(if next == 0 { None } else { tracks.get(next - 1).cloned() });
                        }
                    },
                );
            }
        },
    );
}

#[kompozable]
fn VideoControls(
    p: Rc<dyn VideoPlayerState>,
    title: String,
    subtitles: usize,
    sub_index: usize,
    on_back: impl Fn() + 'static,
    on_subtitles: impl Fn() + 'static,
) {
    let mut dragging = remember(mutable_state_of(None::<f32>));
    let on_back = Rc::new(on_back);
    let on_subtitles = Rc::new(on_subtitles);
    Column(
        modifier = Modifier.fill_max_size().background(Color(0x66000000_i64)),
        content = {
            Row(
                modifier = Modifier.fill_max_width().padding(8.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    IconButton(
                        on_click = { on_back() },
                        content = {
                            VectorIcon(
                                Icons::AutoMirrored::Filled::ArrowBack(),
                                Some("Geri".to_string()),
                                tint = Color::White,
                            )
                        },
                    );
                    Text(
                        title.clone(),
                        color = Color::White,
                        max_lines = 1,
                        overflow = TextOverflow::Ellipsis,
                        modifier = Modifier.weight(1.0),
                    );
                    if subtitles > 0 {
                        IconButton(
                            on_click = { on_subtitles() },
                            content = {
                                VectorIcon(
                                    if sub_index > 0 {
                                        Icons::Filled::ClosedCaption()
                                    } else {
                                        Icons::Filled::ClosedCaptionDisabled()
                                    },
                                    Some("Alt yazı".to_string()),
                                    tint = Color::White,
                                )
                            },
                        );
                    }
                },
            );
            Box(
                modifier = Modifier.weight(1.0).fill_max_width(),
                content_alignment = Alignment::Center,
                content = {
                    Row(
                        vertical_alignment = Alignment::CenterVertically,
                        horizontal_arrangement = Arrangement::spaced_by(24.dp()),
                        content = {
                            IconButton(
                                on_click =
                                    { p.playback().seek_to_millis((p.playback().position_ms() - 10_000).max(0)) },
                                content = {
                                    VectorIcon(
                                        Icons::Filled::Replay10(),
                                        Some("10 sn geri".to_string()),
                                        tint = Color::White,
                                    )
                                },
                            );
                            FilledIconButton(
                                on_click = { if p.is_playing() { p.pause() } else { p.play() } },
                                modifier = Modifier.size(64.dp()),
                                content = {
                                    if p.is_playing() {
                                        VectorIcon(Icons::Filled::Pause(), Some("Duraklat".to_string()));
                                    } else {
                                        VectorIcon(Icons::Filled::PlayArrow(), Some("Oynat".to_string()));
                                    }
                                },
                            );
                            IconButton(
                                on_click = { p.playback().seek_to_millis(p.playback().position_ms() + 30_000) },
                                content = {
                                    VectorIcon(
                                        Icons::Filled::Forward30(),
                                        Some("30 sn ileri".to_string()),
                                        tint = Color::White,
                                    )
                                },
                            );
                        },
                    );
                },
            );
            let dur = p.duration();
            let value = dragging.unwrap_or(if dur > 0.0 { (p.current_time() / dur) as f32 } else { 0.0 });
            Column(
                modifier = Modifier.fill_max_width().padding_hv(16.dp(), 8.dp()),
                content = {
                    Slider(
                        value = value,
                        on_value_change = { dragging = Some(it) },
                        on_value_change_finished = Some(Rc::new({
                            let p = p.clone();
                            move || {
                                if let Some(v) = dragging {
                                    p.playback().seek_to_millis((v as f64 * p.duration() * 1000.0) as i64);
                                }
                                dragging = None;
                            }
                        })),
                        modifier = Modifier.fill_max_width(),
                    );
                    Row(
                        modifier = Modifier.fill_max_width(),
                        horizontal_arrangement = Arrangement::SpaceBetween,
                        content = {
                            Text(
                                duration_text((value as f64 * dur) as u32),
                                color = Color::White,
                                style = MaterialTheme::typography().body_small,
                            );
                            Text(
                                duration_text(dur as u32),
                                color = Color::White,
                                style = MaterialTheme::typography().body_small,
                            );
                        },
                    );
                },
            );
        },
    );
}
