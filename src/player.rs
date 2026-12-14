//! Müzik çalar: KompozR'un oynatıcısı (yalnız ses; Android'de arka planda çalar, sistemin medya denetimlerinde
//! görünür), çekirdeğin kuyruğu, kuyruğun diske ve sunucuya kaydı, dinlenme bildirimi.

use crate::progress::{SunProgress, SunSlider};
use crate::session::Session;
use crate::store;
use crate::ui::{Bar, duration_text, io};
use droidserver_player_core::queue::{Queue, QueueItem};
use droidserver_player_core::subsonic::Song;
use kompoz::media_engine::RepeatMode;
use kompoz::prelude::*;
use std::rc::Rc;

#[derive(Clone)]
pub struct MusicPlayer {
    pub playback: MediaPlaybackState,
    pub queue: MutableState<Queue>,
    pub scope: CoroutineScope,
}

impl MusicPlayer {
    fn items(session: &Session, q: &Queue) -> Vec<MediaItem> {
        q.items
            .iter()
            .map(|i| MediaItem {
                title: Some(i.title.clone()),
                artist: i.artist.clone(),
                artwork_uri: session.cover_url(i.cover_art.as_deref(), 512),
                ..MediaItem::new(session.song_uri(&i.id).unwrap_or_default())
            })
            .collect()
    }

    /// Kuyruğu oynatıcıya verir (çalarak ya da duraklatılmış).
    fn load(&self, session: &Session, mut q: Queue, play: bool) {
        // Sonuna gelinmiş parça (kuyruk bitmiş, ya da son saniyelerinde kapatılmış) baştan açılır; o konumdan çalmak
        // hemen biter. (Süre sunucudan: duraklatılmış yüklenen parçayı oynatıcı çalınana dek açmıyor.)
        if q.current_item().is_some_and(|i| i.duration > 0 && q.position_ms + 2000 >= u64::from(i.duration) * 1000) {
            q.position_ms = 0;
        }
        let items = Self::items(session, &q);
        let start = q.current.unwrap_or(0) as i32;
        let position = q.position_ms;
        store::save_queue(&q);
        self.queue.set(q);
        if items.is_empty() {
            self.playback.stop();
            return;
        }
        let state = if play { InitialPlayerState::PLAY } else { InitialPlayerState::PAUSE };
        named_args!(self.playback.set_playlist(items, start_index = start, initializeplayer_state = state));
        if position > 0 {
            let p = self.playback.clone();
            named_args!(self.scope.launch(
                coroutine = async move {
                    for _ in 0..100 {
                        if p.has_media() && p.duration_ms() > 0 {
                            p.seek_to_millis(position as i64);
                            return;
                        }
                        delay(100).await;
                    }
                }
            ));
        }
    }

    pub fn play(&self, session: &Session, songs: &[Song], start: usize) {
        self.load(session, Queue::play(songs, start), true);
    }

    pub fn shuffle(&self, session: &Session, songs: &[Song]) {
        let mut s = songs.to_vec();
        // Fisher-Yates (getrandom ile).
        for i in (1..s.len()).rev() {
            let mut b = [0u8; 4];
            let _ = getrandom::fill(&mut b);
            s.swap(i, u32::from_le_bytes(b) as usize % (i + 1));
        }
        self.play(session, &s, 0);
    }

    /// Sona ekler; boşsa çalmaya başlar.
    pub fn append(&self, session: &Session, songs: &[Song]) {
        let mut q = self.synced();
        if q.items.is_empty() {
            return self.play(session, songs, 0);
        }
        q.append(songs);
        self.reload_keeping(session, q);
    }

    pub fn play_next(&self, session: &Session, songs: &[Song]) {
        let mut q = self.synced();
        if q.items.is_empty() {
            return self.play(session, songs, 0);
        }
        q.play_next(songs);
        self.reload_keeping(session, q);
    }

    pub fn remove(&self, session: &Session, index: usize) {
        let mut q = self.synced();
        let current = q.current;
        q.remove(index);
        if current == Some(index) {
            let playing = self.playback.is_playing();
            self.load(session, q, playing);
        } else {
            self.reload_keeping(session, q);
        }
    }

    /// Çalan aynı kalarak listeyi yeniler (konumuyla).
    fn reload_keeping(&self, session: &Session, mut q: Queue) {
        q.position_ms = self.playback.position_ms().max(0) as u64;
        let playing = self.playback.is_playing();
        self.load(session, q, playing);
    }

    /// Oynatıcının durumu kuyruğa işlenmiş hali (çalan ve konumu).
    pub fn synced(&self) -> Queue {
        let mut q = self.queue.get();
        let i = self.playback.current_index();
        if i >= 0 && (i as usize) < q.items.len() {
            if q.current != Some(i as usize) {
                q.set_current(i as usize);
            }
            q.position_ms = self.playback.position_ms().max(0) as u64;
        }
        q
    }

    pub fn current(&self) -> Option<QueueItem> {
        let i = self.playback.current_index();
        let q = self.queue.get();
        if i >= 0 { q.items.get(i as usize).cloned() } else { None }
    }
}

/// Kuyruğu açılışta yükler; çalarken kaydeder, sunucuya yazar, dinlenmeyi bildirir. Uygulamanın kökünde bir kez.
#[kompozable]
pub fn PlayerEffects(session: Rc<Session>, player: MusicPlayer) {
    MediaSessionEffect(player.playback.clone());
    // Açılış: diskteki kuyruk, sonra sunucudaki (başka cihazda bırakılan) farklıysa o.
    let (s1, p1) = (session.clone(), player.clone());
    LaunchedEffect(Rc::as_ptr(&session) as usize, {
        let (session, player) = (s1.clone(), p1.clone());
        let local = store::load_queue();
        if player.queue.get().items.is_empty() && !local.items.is_empty() {
            player.load(&session, local.clone(), false);
        }
        if let Some(music) = session.music.clone()
            && let Ok(remote) = io(move || music.play_queue()).await
        {
            let q = Queue::from_server(&remote);
            if !q.items.is_empty() && q.to_server().0 != local.to_server().0 && !player.playback.is_playing() {
                player.load(&session, q, false);
            }
        }
    });
    // Her saniye: kalınan yer, dinlenme; 15 saniyede bir disk, duraklayınca ve dakikada bir sunucu.
    let (s2, p2) = (session.clone(), player.clone());
    LaunchedEffect(Rc::as_ptr(&session) as usize, {
        let (session, player) = (s2.clone(), p2.clone());
        let mut tick = 0u64;
        let mut was_playing = false;
        let mut now_playing: Option<String> = None;
        let mut scrobbled: Option<String> = None;
        loop {
            delay(1000).await;
            tick += 1;
            let playing = player.playback.is_playing();
            let q = player.synced();
            let current = q.current_item().map(|i| i.id.clone());
            if playing && current != now_playing {
                now_playing = current.clone();
                if let (Some(m), Some(id)) = (session.music.clone(), current.clone()) {
                    let _ = io(move || m.scrobble(&id, false)).await;
                }
            }
            let (pos, dur) = (player.playback.position_ms(), player.playback.duration_ms());
            if playing && current.is_some() && current != scrobbled && dur > 0 && (pos * 2 >= dur || pos >= 240_000) {
                scrobbled = current.clone();
                if let (Some(m), Some(id)) = (session.music.clone(), current.clone()) {
                    let _ = io(move || m.scrobble(&id, true)).await;
                }
            }
            if playing || was_playing {
                if q != player.queue.get() && player.queue.get().items.len() == q.items.len() {
                    player.queue.set(q.clone());
                }
                if tick.is_multiple_of(15) || !playing {
                    store::save_queue(&q);
                }
                if (tick.is_multiple_of(60) || !playing)
                    && let Some(m) = session.music.clone()
                {
                    let (ids, cur, position) = q.to_server();
                    let _ = io(move || m.save_play_queue(&ids, cur.as_deref(), position)).await;
                }
            }
            was_playing = playing;
        }
    });
}

/// Alttaki küçük çalar: çalan şarkı, çal/duraklat, sonraki.
#[kompozable]
pub fn MiniPlayer(session: Rc<Session>, player: MusicPlayer, on_open: impl Fn() + 'static) {
    let p = player.playback.clone();
    let Some(item) = player.current() else { return };
    let cover = session.cover_url(item.cover_art.as_deref(), 128);
    let progress = if p.duration_ms() > 0 { p.position_ms() as f32 / p.duration_ms() as f32 } else { 0.0 };
    let on_open = Rc::new(on_open);
    Surface(
        tonal_elevation = 3.dp(),
        modifier = Modifier.fill_max_width().clickable(on_click = { on_open() }),
        content = {
            Column(
                content = {
                    SunProgress(progress, modifier = Modifier.padding_hv(8.dp(), 0.dp()));
                    Row(
                        modifier = Modifier.padding_hv(12.dp(), 6.dp()),
                        vertical_alignment = Alignment::CenterVertically,
                        content = {
                            Cover(cover.clone(), 44.dp());
                            Column(
                                modifier = Modifier.weight(1.0).padding_hv(12.dp(), 0.dp()),
                                content = {
                                    Text(item.title.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis);
                                    Text(
                                        item.artist.clone().unwrap_or_default(),
                                        style = MaterialTheme::typography().body_small,
                                        max_lines = 1,
                                        overflow = TextOverflow::Ellipsis,
                                    );
                                },
                            );
                            PlayPause(p.clone());
                            IconButton(
                                enabled = p.has_next(),
                                on_click = { p.next() },
                                content = { VectorIcon(Icons::Filled::SkipNext(), Some("Sonraki".to_string())) },
                            );
                        },
                    );
                },
            );
        },
    );
}

#[kompozable]
fn PlayPause(p: MediaPlaybackState) {
    let playing = p.is_playing();
    IconButton(
        on_click = { if playing { p.pause() } else { p.play() } },
        content = {
            if playing {
                VectorIcon(Icons::Filled::Pause(), Some("Duraklat".to_string()));
            } else {
                VectorIcon(Icons::Filled::PlayArrow(), Some("Çal".to_string()));
            }
        },
    );
}

/// Kapak resmi (yoksa nota simgesi).
#[kompozable]
pub fn Cover(url: Option<String>, size: Dp) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(8.dp()))
            .background(MaterialTheme::color_scheme().surface_variant),
        content_alignment = Alignment::Center,
        content = {
            match url.clone() {
                Some(u) => AsyncImage(u, None, modifier = Modifier.fill_max_size(), content_scale = ContentScale::Crop),
                None => VectorIcon(Icons::Filled::MusicNote(), None),
            }
        },
    );
}

/// Çalan şarkının tam ekranı.
#[kompozable]
pub fn NowPlayingScreen(
    session: Rc<Session>,
    player: MusicPlayer,
    on_back: Rc<dyn Fn()>,
    on_queue: impl Fn() + 'static,
) {
    let p = player.playback.clone();
    let item = player.current();
    let on_queue = Rc::new(on_queue);
    let mut dragging = remember(mutable_state_of(None::<f32>));
    Column(
        modifier = Modifier.fill_max_size(),
        content = {
            Bar("Çalıyor".to_string(), Some(on_back.clone()), {
                let on_queue = on_queue.clone();
                move || {
                    let on_queue = on_queue.clone();
                    IconButton(
                        on_click = { on_queue() },
                        content = { VectorIcon(Icons::AutoMirrored::Filled::QueueMusic(), Some("Kuyruk".to_string())) },
                    );
                }
            });
            match item.clone() {
                None => Box(
                    modifier = Modifier.fill_max_size(),
                    content_alignment = Alignment::Center,
                    content = { Text("Çalan bir şey yok") },
                ),
                Some(item) => Column(
                    modifier = Modifier.fill_max_size().padding(24.dp()),
                    horizontal_alignment = Alignment::CenterHorizontally,
                    vertical_arrangement = Arrangement::spaced_by(16.dp()),
                    content = {
                        Box(
                            modifier = Modifier.weight(1.0).fill_max_width(),
                            content_alignment = Alignment::Center,
                            content = { Cover(session.cover_url(item.cover_art.as_deref(), 800), 300.dp()) },
                        );
                        Text(item.title.clone(), style = MaterialTheme::typography().title_large, max_lines = 2);
                        Text(
                            format!(
                                "{}{}",
                                item.artist.clone().unwrap_or_default(),
                                item.album.clone().map(|a| format!(" · {a}")).unwrap_or_default()
                            ),
                            style = MaterialTheme::typography().body_medium,
                            max_lines = 1,
                            overflow = TextOverflow::Ellipsis,
                        );
                        let dur = p.duration_ms().max(0);
                        let pos = p.position_ms().max(0);
                        let value = dragging.unwrap_or(if dur > 0 { pos as f32 / dur as f32 } else { 0.0 });
                        SunSlider(
                            value = value,
                            on_value_change = |v| dragging = Some(v),
                            on_value_change_finished = Some(Rc::new({
                                let p = p.clone();
                                move || {
                                    if let Some(v) = dragging {
                                        p.seek_to_millis((v as f64 * p.duration_ms() as f64) as i64);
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
                                    duration_text((value * dur as f32 / 1000.0) as u32),
                                    style = MaterialTheme::typography().body_small,
                                );
                                Text(
                                    duration_text((dur / 1000) as u32),
                                    style = MaterialTheme::typography().body_small,
                                );
                            },
                        );
                        Row(
                            vertical_alignment = Alignment::CenterVertically,
                            horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                            content = {
                                let shuffle = p.shuffle();
                                IconToggleButton(
                                    checked = shuffle,
                                    on_checked_change = { p.set_shuffle(it) },
                                    content = { VectorIcon(Icons::Filled::Shuffle(), Some("Karıştır".to_string())) },
                                );
                                IconButton(
                                    on_click = { p.previous() },
                                    content =
                                        { VectorIcon(Icons::Filled::SkipPrevious(), Some("Önceki".to_string())) },
                                );
                                FilledIconButton(
                                    on_click = { if p.is_playing() { p.pause() } else { p.play() } },
                                    modifier = Modifier.size(64.dp()),
                                    content = {
                                        if p.is_playing() {
                                            VectorIcon(Icons::Filled::Pause(), Some("Duraklat".to_string()));
                                        } else {
                                            VectorIcon(Icons::Filled::PlayArrow(), Some("Çal".to_string()));
                                        }
                                    },
                                );
                                IconButton(
                                    enabled = p.has_next(),
                                    on_click = { p.next() },
                                    content = { VectorIcon(Icons::Filled::SkipNext(), Some("Sonraki".to_string())) },
                                );
                                let repeat = p.repeat_mode();
                                IconButton(
                                    on_click = {
                                        p.set_repeat_mode(match repeat {
                                            RepeatMode::OFF => RepeatMode::ALL,
                                            RepeatMode::ALL => RepeatMode::ONE,
                                            _ => RepeatMode::OFF,
                                        })
                                    },
                                    content = {
                                        match repeat {
                                            RepeatMode::ONE => VectorIcon(
                                                Icons::Filled::RepeatOne(),
                                                Some("Biri yinelenir".to_string()),
                                            ),
                                            RepeatMode::ALL => VectorIcon(
                                                Icons::Filled::RepeatOn(),
                                                Some("Hepsi yinelenir".to_string()),
                                            ),
                                            _ => VectorIcon(Icons::Filled::Repeat(), Some("Yineleme yok".to_string())),
                                        }
                                    },
                                );
                            },
                        );
                    },
                ),
            }
        },
    );
}

/// Kuyruk: dokununca o şarkıya geçer; çıkarılabilir.
#[kompozable]
pub fn QueueScreen(session: Rc<Session>, player: MusicPlayer, on_back: Rc<dyn Fn()>) {
    let q = player.queue.get();
    let current = player.playback.current_index();
    Column(
        modifier = Modifier.fill_max_size(),
        content = {
            Bar(format!("Kuyruk ({})", q.items.len()), Some(on_back.clone()), || {});
            LazyColumn(
                modifier = Modifier.fill_max_size(),
                content = |list: &mut LazyListScope| {
                    let items: Vec<(usize, QueueItem)> = q.items.iter().cloned().enumerate().collect();
                    let (session, player) = (session.clone(), player.clone());
                    list.items_list(
                        items,
                        item_content = move |(i, item): &(usize, QueueItem)| {
                            let (i, item) = (*i, item.clone());
                            let (session, player) = (session.clone(), player.clone());
                            let p = player.playback.clone();
                            ListItem(
                                headline_content = {
                                    Text(
                                        item.title.clone(),
                                        max_lines = 1,
                                        overflow = TextOverflow::Ellipsis,
                                        color = if i as i32 == current {
                                            MaterialTheme::color_scheme().primary
                                        } else {
                                            Color::Unspecified
                                        },
                                    )
                                },
                                supporting_content = crate::ui::slot(kompozable_lambda!(move || Text(
                                    format!(
                                        "{} · {}",
                                        item.artist.clone().unwrap_or_default(),
                                        duration_text(item.duration)
                                    ),
                                    max_lines = 1
                                ))),
                                trailing_content = crate::ui::slot(kompozable_lambda!(move || {
                                    let (session, player) = (session.clone(), player.clone());
                                    IconButton(
                                        on_click = { player.remove(&session, i) },
                                        content = { VectorIcon(Icons::Filled::Close(), Some("Çıkar".to_string())) },
                                    )
                                })),
                                modifier = Modifier.clickable(on_click = { p.skip_to(i as i32) }),
                            );
                        },
                    );
                },
            );
        },
    );
}
