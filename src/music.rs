//! Müzik ekranları: kitaplık, sanatçılar, albümler, çalma listeleri, yıldızlılar, arama.

use crate::player::Cover;
use crate::ui::{Bar, Load, Loaded, duration_text, io, slot};
use crate::{Ctx, Screen};
use droidserver_player_core::subsonic::{Album, AlbumOrder, Artist, Playlist, SearchResult, Song, StarTarget};
use kompoz::prelude::*;
use std::rc::Rc;

/// Müzik hesabı yoksa açıklama.
#[kompozable]
fn NoMusic() {
    Box(
        modifier = Modifier.fill_max_size().padding(24.dp()),
        content_alignment = Alignment::Center,
        content = { Text("Müzik hesabı ayarlanmadı. Ayarlar'dan DroidServer'ın müzik hesabını ekleyin.") },
    );
}

#[kompozable]
pub fn MusicHome(ctx: Ctx) {
    let Some(music) = ctx.session.music.clone() else {
        Column(
            content = {
                Bar("Müzik".to_string(), None, || {});
                NoMusic();
            },
        );
        return;
    };
    let mut attempt = remember(mutable_state_of(0));
    let mut recent = remember(mutable_state_of(Load::<Vec<Album>>::Loading));
    let m = music.clone();
    LaunchedEffect(attempt, {
        let m = m.clone();
        recent = io(move || m.albums(AlbumOrder::Newest, 20, 0)).await.into();
    });
    let scope = remember_coroutine_scope();
    let mut message = remember(mutable_state_of(None::<String>));
    let nav = ctx.nav.clone();
    Column(
        modifier = Modifier.fill_max_size(),
        content = {
            Bar("Müzik".to_string(), None, {
                let nav = nav.clone();
                move || {
                    let nav = nav.clone();
                    IconButton(
                        on_click = { nav.push(Screen::Search) },
                        content = { VectorIcon(Icons::Filled::Search(), Some("Ara".to_string())) },
                    );
                }
            });
            LazyColumn(
                modifier = Modifier.fill_max_size(),
                content = |list: &mut LazyListScope| {
                    for (label, icon, screen) in [
                        ("Sanatçılar", Icons::Filled::Person(), Screen::Artists),
                        ("Albümler", Icons::Filled::Album(), Screen::Albums),
                        ("Çalma listeleri", Icons::AutoMirrored::Filled::QueueMusic(), Screen::Playlists),
                        ("Yıldızlılar", Icons::Filled::Star(), Screen::Starred),
                    ] {
                        let nav = nav.clone();
                        list.item(
                            content = {
                                let (nav, screen, icon) = (nav.clone(), screen.clone(), icon.clone());
                                ListItem(
                                    headline_content = { Text(label) },
                                    leading_content = slot(kompozable_lambda!(move || VectorIcon(icon.clone(), None))),
                                    modifier = Modifier.clickable(on_click = { nav.push(screen.clone()) }),
                                );
                            },
                        );
                    }
                    let (ctx, music, scope) = (ctx.clone(), music.clone(), scope.clone());
                    list.item(
                        content = {
                            let (ctx, music, scope) = (ctx.clone(), music.clone(), scope.clone());
                            ListItem(
                                headline_content = { Text("Rastgele çal") },
                                supporting_content = message
                                    .clone()
                                    .map(|m| -> Rc<dyn Fn()> { Rc::new(kompozable_lambda!(move || Text(m.clone()))) }),
                                leading_content =
                                    slot(kompozable_lambda!(|| VectorIcon(Icons::Filled::Shuffle(), None))),
                                modifier = Modifier.clickable(
                                    on_click = {
                                        let (ctx, music) = (ctx.clone(), music.clone());
                                        scope.launch({
                                            match io(move || music.random_songs(100)).await {
                                                Ok(songs) if !songs.is_empty() => {
                                                    message = None;
                                                    ctx.player.play(&ctx.session, &songs, 0);
                                                    ctx.nav.push(Screen::NowPlaying);
                                                }
                                                Ok(_) => message = Some("Kitaplık boş".into()),
                                                Err(e) => message = Some(e.to_string()),
                                            }
                                        });
                                    },
                                ),
                            );
                        },
                    );
                    list.item(
                        content = {
                            Text(
                                "Son eklenenler",
                                style = MaterialTheme::typography().title_medium,
                                modifier = Modifier.padding_hv(16.dp(), 12.dp()),
                            );
                        },
                    );
                    let ctx = ctx.clone();
                    list.item(
                        content = {
                            let ctx = ctx.clone();
                            match recent.clone() {
                                Load::Loading => LinearProgressIndicator_indeterminate(),
                                Load::Failed(e) => Text(
                                    e.clone(),
                                    color = MaterialTheme::color_scheme().error,
                                    modifier = Modifier.padding(16.dp()),
                                ),
                                Load::Ready(albums) => LazyRow(
                                    content_padding = PaddingValues::hv(12.dp(), 0.dp()),
                                    horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                                    content = |row: &mut LazyListScope| {
                                        let ctx = ctx.clone();
                                        row.items_list(
                                            albums.clone(),
                                            item_content = move |a: &Album| AlbumCard(ctx.clone(), a.clone()),
                                        );
                                    },
                                ),
                            }
                        },
                    );
                },
            );
        },
    );
}

#[kompozable]
fn LinearProgressIndicator_indeterminate() {
    IndeterminateLinearProgressIndicator(modifier = Modifier.fill_max_width().padding(16.dp()));
}

#[kompozable]
fn AlbumCard(ctx: Ctx, album: Album) {
    let nav = ctx.nav.clone();
    let (id, name) = (album.id.clone(), album.name.clone());
    Column(
        modifier = Modifier.width(140.dp()).clickable(on_click = { nav.push(Screen::Album(id.clone(), name.clone())) }),
        content = {
            Cover(ctx.session.cover_url(album.cover_art.as_deref(), 300), 140.dp());
            Text(
                album.name.clone(),
                max_lines = 1,
                overflow = TextOverflow::Ellipsis,
                style = MaterialTheme::typography().body_medium,
            );
            Text(
                album.artist.clone().unwrap_or_default(),
                max_lines = 1,
                overflow = TextOverflow::Ellipsis,
                style = MaterialTheme::typography().body_small,
            );
        },
    );
}

#[kompozable]
fn AlbumRow(ctx: Ctx, album: Album) {
    let nav = ctx.nav.clone();
    let (id, name) = (album.id.clone(), album.name.clone());
    let cover = ctx.session.cover_url(album.cover_art.as_deref(), 128);
    let line = [album.artist.clone(), album.year.map(|y| y.to_string()), Some(format!("{} şarkı", album.song_count))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    ListItem(
        headline_content = { Text(album.name.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis) },
        supporting_content =
            slot(kompozable_lambda!(move || Text(line.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis))),
        leading_content = slot(kompozable_lambda!(move || Cover(cover.clone(), 48.dp()))),
        modifier = Modifier.clickable(on_click = { nav.push(Screen::Album(id.clone(), name.clone())) }),
    );
}

#[kompozable]
fn ArtistRow(ctx: Ctx, artist: Artist) {
    let nav = ctx.nav.clone();
    let (id, name) = (artist.id.clone(), artist.name.clone());
    let count = artist.album_count;
    ListItem(
        headline_content = { Text(artist.name.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis) },
        supporting_content = slot(kompozable_lambda!(move || Text(format!("{count} albüm")))),
        leading_content = slot(kompozable_lambda!(|| VectorIcon(Icons::Filled::Person(), None))),
        modifier = Modifier.clickable(on_click = { nav.push(Screen::Artist(id.clone(), name.clone())) }),
    );
}

/// Şarkı satırı: dokununca listeyi o şarkıdan çalar; sağdaki düğme sıraya ekler.
#[kompozable]
fn SongRow(ctx: Ctx, songs: Rc<Vec<Song>>, index: usize, show_cover: bool) {
    let song = songs[index].clone();
    let current = ctx.player.current().map(|c| c.id) == Some(song.id.clone());
    let cover = if show_cover { ctx.session.cover_url(song.cover_art.as_deref(), 128) } else { None };
    let line = format!(
        "{}{}",
        song.artist.clone().unwrap_or_default(),
        if song.duration > 0 { format!(" · {}", duration_text(song.duration)) } else { String::new() }
    );
    let track = song.track;
    let (c1, c2) = (ctx.clone(), ctx.clone());
    let s2 = song.clone();
    ListItem(
        headline_content = {
            Text(
                song.title.clone(),
                max_lines = 1,
                overflow = TextOverflow::Ellipsis,
                color = if current { MaterialTheme::color_scheme().primary } else { Color::Unspecified },
            )
        },
        supporting_content =
            slot(kompozable_lambda!(move || Text(line.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis))),
        leading_content = slot(kompozable_lambda!(move || {
            if show_cover {
                Cover(cover.clone(), 48.dp());
            } else {
                Text(track.map(|t| t.to_string()).unwrap_or_default(), modifier = Modifier.width(28.dp()));
            }
        })),
        trailing_content = slot(kompozable_lambda!(move || {
            let (ctx, song) = (c2.clone(), s2.clone());
            IconButton(
                on_click = { ctx.player.append(&ctx.session, std::slice::from_ref(&song)) },
                content = { VectorIcon(Icons::AutoMirrored::Filled::PlaylistAdd(), Some("Sıraya ekle".to_string())) },
            )
        })),
        modifier = Modifier.clickable(on_click = { c1.player.play(&c1.session, &songs, index) }),
    );
}

/// Çal, karıştır, sıraya ekle, indir.
#[kompozable]
fn SongActions(ctx: Ctx, songs: Rc<Vec<Song>>) {
    let mut done = remember(mutable_state_of(false));
    Row(
        modifier = Modifier.padding_hv(16.dp(), 8.dp()),
        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            Button(
                enabled = !songs.is_empty(),
                on_click = {
                    ctx.player.play(&ctx.session, &songs, 0);
                    ctx.nav.push(Screen::NowPlaying);
                },
                content = { Text("Çal") },
            );
            FilledTonalButton(
                enabled = !songs.is_empty(),
                on_click = {
                    ctx.player.shuffle(&ctx.session, &songs);
                    ctx.nav.push(Screen::NowPlaying);
                },
                content = { Text("Karıştır") },
            );
            IconButton(
                enabled = !songs.is_empty(),
                on_click = { ctx.player.append(&ctx.session, &songs) },
                content = { VectorIcon(Icons::AutoMirrored::Filled::PlaylistAdd(), Some("Sıraya ekle".to_string())) },
            );
            IconButton(
                enabled = !songs.is_empty() && !done,
                on_click = {
                    ctx.session.download_songs(&songs);
                    ctx.downloads_changed();
                    done = true;
                },
                content = {
                    if done {
                        VectorIcon(Icons::Filled::DownloadDone(), Some("İndirilecek".to_string()));
                    } else {
                        VectorIcon(Icons::Filled::Download(), Some("İndir".to_string()));
                    }
                },
            );
        },
    );
}

#[kompozable]
pub fn ArtistsScreen(ctx: Ctx) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember(mutable_state_of(Load::<Vec<Artist>>::Loading));
    LaunchedEffect(attempt, {
        let m = music.clone();
        data = Load::Loading;
        data = io(move || m.artists()).await.into();
    });
    Column(
        content = {
            Bar("Sanatçılar".to_string(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |artists: Vec<Artist>| {
                    let ctx = ctx.clone();
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            let ctx = ctx.clone();
                            list.items_list(
                                artists.clone(),
                                item_content = move |a: &Artist| ArtistRow(ctx.clone(), a.clone()),
                            );
                        },
                    );
                },
            );
        },
    );
}

#[kompozable]
pub fn ArtistScreen(ctx: Ctx, id: String, name: String) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember_keyed(id.clone(), mutable_state_of(Load::<Artist>::Loading));
    LaunchedEffect((id.clone(), attempt), {
        let (m, id) = (music.clone(), id.clone());
        data = io(move || m.artist(&id)).await.into();
    });
    let star = StarTarget::Artist(id.clone());
    Column(
        content = {
            Bar(name.clone(), Some(ctx.nav.back()), {
                let current = data;
                let (ctx, star, starred) =
                    (ctx.clone(), star.clone(), matches!(current, Load::Ready(a) if a.starred.is_some()));
                move || StarButton(ctx.clone(), star.clone(), starred)
            });
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |artist: Artist| {
                    let ctx = ctx.clone();
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            let ctx = ctx.clone();
                            list.items_list(
                                artist.albums.clone(),
                                item_content = move |a: &Album| AlbumRow(ctx.clone(), a.clone()),
                            );
                        },
                    );
                },
            );
        },
    );
}

/// Yıldız düğmesi (sunucuda yıldızlar / kaldırır).
#[kompozable]
fn StarButton(ctx: Ctx, target: StarTarget, starred: bool) {
    let mut on = remember_keyed((format!("{target:?}"), starred), mutable_state_of(starred));
    let scope = remember_coroutine_scope();
    let music = ctx.session.music.clone();
    IconToggleButton(
        checked = on,
        on_checked_change = {
            let (music, target) = (music.clone(), target.clone());
            let want = it;
            on = want;
            scope.launch({
                if let Some(m) = music.clone() {
                    let t = target.clone();
                    if io(move || m.star(&t, want)).await.is_err() {
                        on = !want;
                    }
                }
            });
        },
        content = {
            if on {
                VectorIcon(Icons::Filled::Star(), Some("Yıldızı kaldır".to_string()));
            } else {
                VectorIcon(Icons::Filled::StarBorder(), Some("Yıldızla".to_string()));
            }
        },
    );
}

#[kompozable]
pub fn AlbumsScreen(ctx: Ctx) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember(mutable_state_of(Load::<Vec<Album>>::Loading));
    LaunchedEffect(attempt, {
        let m = music.clone();
        data = io(move || m.albums(AlbumOrder::Alphabetical, 500, 0)).await.into();
    });
    Column(
        content = {
            Bar("Albümler".to_string(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |albums: Vec<Album>| {
                    let ctx = ctx.clone();
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            let ctx = ctx.clone();
                            list.items_list(
                                albums.clone(),
                                item_content = move |a: &Album| AlbumRow(ctx.clone(), a.clone()),
                            );
                        },
                    );
                },
            );
        },
    );
}

#[kompozable]
pub fn AlbumScreen(ctx: Ctx, id: String, name: String) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember_keyed(id.clone(), mutable_state_of(Load::<Album>::Loading));
    LaunchedEffect((id.clone(), attempt), {
        let (m, id) = (music.clone(), id.clone());
        data = io(move || m.album(&id)).await.into();
    });
    let star = StarTarget::Album(id.clone());
    Column(
        content = {
            Bar(name.clone(), Some(ctx.nav.back()), {
                let current = data;
                let (ctx, star, starred) =
                    (ctx.clone(), star.clone(), matches!(current, Load::Ready(a) if a.starred.is_some()));
                move || StarButton(ctx.clone(), star.clone(), starred)
            });
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |album: Album| {
                    let ctx = ctx.clone();
                    let songs = Rc::new(album.songs.clone());
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            let (ctx, album, songs) = (ctx.clone(), album.clone(), songs.clone());
                            {
                                let (ctx, album, songs) = (ctx.clone(), album.clone(), songs.clone());
                                list.item(
                                    content = {
                                        Row(
                                            modifier = Modifier.padding(16.dp()),
                                            vertical_alignment = Alignment::CenterVertically,
                                            content = {
                                                Cover(ctx.session.cover_url(album.cover_art.as_deref(), 400), 120.dp());
                                                Column(
                                                    modifier = Modifier.padding_hv(16.dp(), 0.dp()),
                                                    content = {
                                                        Text(
                                                            album.name.clone(),
                                                            style = MaterialTheme::typography().title_medium,
                                                        );
                                                        Text(
                                                            album.artist.clone().unwrap_or_default(),
                                                            style = MaterialTheme::typography().body_medium,
                                                        );
                                                        Text(
                                                            [
                                                                album.year.map(|y| y.to_string()),
                                                                album.genre.clone(),
                                                                Some(duration_text(album.duration)),
                                                            ]
                                                            .into_iter()
                                                            .flatten()
                                                            .collect::<Vec<_>>()
                                                            .join(" · "),
                                                            style = MaterialTheme::typography().body_small,
                                                        );
                                                    },
                                                );
                                            },
                                        );
                                        SongActions(ctx.clone(), songs.clone());
                                    },
                                );
                            }
                            let indices: Vec<usize> = (0..songs.len()).collect();
                            list.items_list(
                                indices,
                                item_content = move |i: &usize| SongRow(ctx.clone(), songs.clone(), *i, false),
                            );
                        },
                    );
                },
            );
        },
    );
}

#[kompozable]
pub fn PlaylistsScreen(ctx: Ctx) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember(mutable_state_of(Load::<Vec<Playlist>>::Loading));
    LaunchedEffect(attempt, {
        let m = music.clone();
        data = io(move || m.playlists()).await.into();
    });
    Column(
        content = {
            Bar("Çalma listeleri".to_string(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |lists: Vec<Playlist>| {
                    let ctx = ctx.clone();
                    if lists.is_empty() {
                        Text("Çalma listesi yok", modifier = Modifier.padding(24.dp()));
                    }
                    LazyColumn(
                        content = |list: &mut LazyListScope| {
                            let ctx = ctx.clone();
                            list.items_list(
                                lists.clone(),
                                item_content = move |p: &Playlist| {
                                    let nav = ctx.nav.clone();
                                    let (id, name, count) = (p.id.clone(), p.name.clone(), p.song_count);
                                    ListItem(
                                        headline_content = { Text(name.clone()) },
                                        supporting_content =
                                            slot(kompozable_lambda!(move || Text(format!("{count} şarkı")))),
                                        modifier = Modifier.clickable(
                                            on_click = { nav.push(Screen::Playlist(id.clone(), name.clone())) },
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

#[kompozable]
pub fn PlaylistScreen(ctx: Ctx, id: String, name: String) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember_keyed(id.clone(), mutable_state_of(Load::<Playlist>::Loading));
    LaunchedEffect((id.clone(), attempt), {
        let (m, id) = (music.clone(), id.clone());
        data = io(move || m.playlist(&id)).await.into();
    });
    Column(
        content = {
            Bar(name.clone(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            Loaded(
                data,
                move || attempt += 1,
                move |p: Playlist| {
                    SongList(ctx.clone(), Rc::new(p.songs.clone()));
                },
            );
        },
    );
}

/// Şarkılar (eylem düğmeleriyle).
#[kompozable]
fn SongList(ctx: Ctx, songs: Rc<Vec<Song>>) {
    LazyColumn(
        content = |list: &mut LazyListScope| {
            let (ctx, songs) = (ctx.clone(), songs.clone());
            {
                let (ctx, songs) = (ctx.clone(), songs.clone());
                list.item(content = { SongActions(ctx.clone(), songs.clone()) });
            }
            let indices: Vec<usize> = (0..songs.len()).collect();
            list.items_list(indices, item_content = move |i: &usize| SongRow(ctx.clone(), songs.clone(), *i, true));
        },
    );
}

#[kompozable]
pub fn StarredScreen(ctx: Ctx) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut attempt = remember(mutable_state_of(0));
    let mut data = remember(mutable_state_of(Load::<SearchResult>::Loading));
    LaunchedEffect(attempt, {
        let m = music.clone();
        data = io(move || m.starred()).await.into();
    });
    Column(
        content = {
            Bar("Yıldızlılar".to_string(), Some(ctx.nav.back()), || {});
            let ctx = ctx.clone();
            Loaded(data, move || attempt += 1, move |r: SearchResult| Results(ctx.clone(), r));
        },
    );
}

/// Sanatçı, albüm ve şarkı bölümleri.
#[kompozable]
fn Results(ctx: Ctx, r: SearchResult) {
    if r.artists.is_empty() && r.albums.is_empty() && r.songs.is_empty() {
        Text("Sonuç yok", modifier = Modifier.padding(24.dp()));
        return;
    }
    LazyColumn(
        content = |list: &mut LazyListScope| {
            let header = |list: &mut LazyListScope, title: &'static str| {
                list.item(
                    content = {
                        Text(
                            title,
                            style = MaterialTheme::typography().title_small,
                            modifier = Modifier.padding_hv(16.dp(), 8.dp()),
                        );
                    },
                );
            };
            if !r.artists.is_empty() {
                header(list, "Sanatçılar");
                let ctx = ctx.clone();
                list.items_list(r.artists.clone(), item_content = move |a: &Artist| ArtistRow(ctx.clone(), a.clone()));
            }
            if !r.albums.is_empty() {
                header(list, "Albümler");
                let ctx = ctx.clone();
                list.items_list(r.albums.clone(), item_content = move |a: &Album| AlbumRow(ctx.clone(), a.clone()));
            }
            if !r.songs.is_empty() {
                header(list, "Şarkılar");
                let (ctx, songs) = (ctx.clone(), Rc::new(r.songs.clone()));
                let indices: Vec<usize> = (0..songs.len()).collect();
                list.items_list(indices, item_content = move |i: &usize| SongRow(ctx.clone(), songs.clone(), *i, true));
            }
        },
    );
}

#[kompozable]
pub fn SearchScreen(ctx: Ctx) {
    let music = ctx.session.music.clone().expect("müzik");
    let mut query = remember_saveable(mutable_state_of(String::new()));
    let mut data = remember(mutable_state_of(None::<Load<SearchResult>>));
    LaunchedEffect(query.clone(), {
        let q = query.trim().to_string();
        if q.is_empty() {
            data = None;
            return;
        }
        delay(400).await;
        data = Some(Load::Loading);
        let m = music.clone();
        data = Some(io(move || m.search(&q, 20)).await.into());
    });
    Column(
        content = {
            Bar("Ara".to_string(), Some(ctx.nav.back()), || {});
            StringOutlinedTextField(
                query,
                { query = it },
                modifier = Modifier.fill_max_width().padding_hv(16.dp(), 4.dp()),
                placeholder = slot(kompozable_lambda!(|| Text("Sanatçı, albüm, şarkı"))),
                single_line = true,
            );
            let ctx = ctx.clone();
            if let Some(d) = data {
                Loaded(d, || {}, move |r: SearchResult| Results(ctx.clone(), r));
            }
        },
    );
}
