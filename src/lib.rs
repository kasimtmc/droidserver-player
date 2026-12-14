//! DroidServer Player: DroidServer'ın müzik ve video hizmetleri için istemci. Masaüstünün programı (main.rs) ve
//! Android'in etkinliği (`android_app!`) aynı arayüzü gösterir.

#![allow(non_snake_case)]

mod downloads_ui;
mod music;
mod player;
mod progress;
mod session;
mod settings_screen;
mod store;
mod ui;
mod video;

use downloads_ui::{DownloadWorker, DownloadsScreen, SharedProgress};
use droidserver_player_core::video::VideoItem;
use kompoz::prelude::*;
use player::{MiniPlayer, MusicPlayer, NowPlayingScreen, PlayerEffects, QueueScreen};
use session::Session;
use settings_screen::SettingsScreen;
use std::rc::Rc;
use store::Settings;

/// Uygulamanın adı: penceresinin başlığı.
pub const TITLE: &str = "DroidServer Player";

#[derive(Clone, PartialEq, Debug)]
pub enum Screen {
    MusicHome,
    Artists,
    Artist(String, String),
    Albums,
    Album(String, String),
    Playlists,
    Playlist(String, String),
    Starred,
    Search,
    NowPlaying,
    Queue,
    VideoHome,
    VideoDir { folder: String, path: String },
    VideoPlay { folder: String, item: VideoItem },
    Downloads,
    Settings,
}

/// Ekran yığını.
#[derive(Clone)]
pub struct Nav {
    stack: MutableState<Vec<Screen>>,
}

impl Nav {
    pub fn push(&self, s: Screen) {
        let mut v = self.stack.get();
        if v.last() != Some(&s) {
            v.push(s);
            self.stack.set(v);
        }
    }

    pub fn pop(&self) {
        let mut v = self.stack.get();
        if v.len() > 1 {
            v.pop();
            self.stack.set(v);
        }
    }

    pub fn back(&self) -> Rc<dyn Fn()> {
        let nav = self.clone();
        Rc::new(move || nav.pop())
    }
}

/// Ekranların paylaştığı her şey.
#[derive(Clone)]
pub struct Ctx {
    pub session: Rc<Session>,
    pub player: MusicPlayer,
    pub nav: Nav,
    pub downloads_version: MutableState<u64>,
    pub video_refresh: MutableState<u64>,
    pub progress: SharedProgress,
    pub progress_ui: MutableState<Option<(String, u64, Option<u64>)>>,
    pub failed: MutableState<Vec<(String, String)>>,
}

impl Ctx {
    pub fn downloads_changed(&self) {
        self.downloads_version.set(self.downloads_version.get() + 1);
    }

    /// İndirme durumu: yok, sürüyor/bekliyor (`false`), bitti (`true`).
    pub fn download_state(&self, key: &str) -> Option<bool> {
        let _ = self.downloads_version.get();
        self.session.downloads.lock().unwrap().get(key).map(|d| d.done)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Music,
    Video,
    Downloads,
    Settings,
}

impl Tab {
    fn root(self) -> Screen {
        match self {
            Tab::Music => Screen::MusicHome,
            Tab::Video => Screen::VideoHome,
            Tab::Downloads => Screen::Downloads,
            Tab::Settings => Screen::Settings,
        }
    }
}

/// Sistemin renkleri (Android 12+ duvar kâğıdı), yoksa DroidServer'ın yeşilinden Material You paleti.
fn color_scheme(dark: bool) -> ColorScheme {
    let palette = LocalDynamicTonalPalette.current().unwrap_or_else(|| {
        kompoz::graphics::material_color::palettes::DynamicTonalPalette::from_seed(Color(0xFF2E7D32_i64))
    });
    if dark { dynamic_dark_color_scheme_of(&palette) } else { dynamic_light_color_scheme_of(&palette) }
}

#[kompozable]
pub fn App() {
    session::install_media_http();
    let mut settings = remember(mutable_state_of(Settings::load()));
    MaterialTheme(
        color_scheme = color_scheme(is_system_in_dark_theme()),
        content = {
            Surface(
                modifier = Modifier.fill_max_size(),
                content = {
                    if settings.server.is_none() {
                        SettingsScreen(settings, move |s| settings = s, None);
                    } else {
                        Main(settings, move |s| settings = s);
                    }
                },
            );
        },
    );
}

#[kompozable]
fn Main(settings: Settings, on_settings: impl Fn(Settings) + 'static) {
    let config = settings.server.clone().expect("sunucu");
    let session = remember_keyed(config.clone(), move || Rc::new(Session::new(config.clone())));
    let playback = remember(|| named_args!(create_media_playback_state(audio_only = true)));
    let scope = remember_coroutine_scope();
    let queue = remember(|| mutable_state_of(droidserver_player_core::queue::Queue::default()));
    let player = MusicPlayer { playback: playback.clone(), queue: queue.clone(), scope: scope.clone() };
    let tab = remember(mutable_state_of(Tab::Music));
    let stack = remember(|| mutable_state_of(vec![Screen::MusicHome]));
    let nav = Nav { stack: stack.clone() };
    let ctx = Ctx {
        session: session.clone(),
        player: player.clone(),
        nav: nav.clone(),
        downloads_version: remember(|| mutable_state_of(0u64)),
        video_refresh: remember(|| mutable_state_of(0u64)),
        progress: remember(SharedProgress::default),
        progress_ui: remember(|| mutable_state_of(None)),
        failed: remember(|| mutable_state_of(Vec::new())),
    };
    PlayerEffects(session.clone(), player.clone());
    DownloadWorker(ctx.clone());
    let screens = stack.get();
    let top = screens.last().cloned().unwrap_or(Screen::MusicHome);
    BackHandler(enabled = screens.len() > 1, on_back = { nav.pop() });
    let on_settings: Rc<dyn Fn(Settings)> = Rc::new(on_settings);
    // Video tam ekran: çubuklar yok.
    if let Screen::VideoPlay { folder, item } = top.clone() {
        video::VideoPlayScreen(ctx.clone(), folder, item);
        return;
    }
    let tabs =
        [(Tab::Music, "Müzik"), (Tab::Video, "Video"), (Tab::Downloads, "İndirilenler"), (Tab::Settings, "Ayarlar")];
    let select = {
        let (stack, tab) = (stack.clone(), tab.clone());
        Rc::new(move |t: Tab| {
            tab.set(t);
            stack.set(vec![t.root()]);
        })
    };
    let mini = !matches!(top, Screen::NowPlaying);
    BoxWithConstraints(
        modifier = Modifier.fill_max_size(),
        content = |c: &BoxWithConstraintsScope| {
            let (ctx, top, settings, on_settings, select) =
                (ctx.clone(), top.clone(), settings.clone(), on_settings.clone(), select.clone());
            // Geniş pencere (masaüstü, tablet): yan ray; telefon: alt çubuk.
            if c.max_width() >= 600.dp() {
                Row(
                    modifier = Modifier.fill_max_size(),
                    content = {
                        NavigationRail(
                            content = {
                                for (t, label) in tabs {
                                    let select = select.clone();
                                    NavigationRailItem(
                                        selected = tab.get() == t,
                                        on_click = { select(t) },
                                        icon = { VectorIcon(tab_icon(t), None) },
                                        label = ui::slot(kompozable_lambda!(move || Text(label))),
                                    );
                                }
                            },
                        );
                        Column(
                            modifier = Modifier.weight(1.0).fill_max_height(),
                            content = {
                                Box(
                                    modifier = Modifier.weight(1.0).fill_max_width(),
                                    content = {
                                        ScreenContent(ctx.clone(), top.clone(), settings.clone(), on_settings.clone())
                                    },
                                );
                                if mini {
                                    let nav = ctx.nav.clone();
                                    MiniPlayer(ctx.session.clone(), ctx.player.clone(), move || {
                                        nav.push(Screen::NowPlaying)
                                    });
                                }
                            },
                        );
                    },
                );
            } else {
                Scaffold(
                    content_window_insets = WindowInsets(),
                    bottom_bar = {
                        Column(
                            content = {
                                if mini {
                                    let nav = ctx.nav.clone();
                                    MiniPlayer(ctx.session.clone(), ctx.player.clone(), move || {
                                        nav.push(Screen::NowPlaying)
                                    });
                                }
                                NavigationBar(
                                    content = {
                                        for (t, label) in tabs {
                                            let select = select.clone();
                                            NavigationBarItem(
                                                selected = tab.get() == t,
                                                on_click = { select(t) },
                                                icon = { VectorIcon(tab_icon(t), None) },
                                                label = ui::slot(kompozable_lambda!(move || Text(label))),
                                            );
                                        }
                                    },
                                );
                            },
                        );
                    },
                    content = |padding: PaddingValues| {
                        Box(
                            modifier = Modifier.padding_values(padding).fill_max_size(),
                            content =
                                { ScreenContent(ctx.clone(), top.clone(), settings.clone(), on_settings.clone()) },
                        );
                    },
                );
            }
        },
    );
}

fn tab_icon(t: Tab) -> ImageVector {
    match t {
        Tab::Music => Icons::Filled::LibraryMusic(),
        Tab::Video => Icons::Filled::VideoLibrary(),
        Tab::Downloads => Icons::Filled::Download(),
        Tab::Settings => Icons::Filled::Settings(),
    }
}

/// Yığının üstündeki ekran.
#[kompozable]
fn ScreenContent(ctx: Ctx, top: Screen, settings: Settings, on_settings: Rc<dyn Fn(Settings)>) {
    match top {
        Screen::MusicHome => music::MusicHome(ctx),
        Screen::Artists => music::ArtistsScreen(ctx),
        Screen::Artist(id, name) => music::ArtistScreen(ctx, id, name),
        Screen::Albums => music::AlbumsScreen(ctx),
        Screen::Album(id, name) => music::AlbumScreen(ctx, id, name),
        Screen::Playlists => music::PlaylistsScreen(ctx),
        Screen::Playlist(id, name) => music::PlaylistScreen(ctx, id, name),
        Screen::Starred => music::StarredScreen(ctx),
        Screen::Search => music::SearchScreen(ctx),
        Screen::NowPlaying => {
            let nav = ctx.nav.clone();
            NowPlayingScreen(ctx.session.clone(), ctx.player.clone(), ctx.nav.back(), move || nav.push(Screen::Queue));
        }
        Screen::Queue => QueueScreen(ctx.session.clone(), ctx.player.clone(), ctx.nav.back()),
        Screen::VideoHome => video::VideoHome(ctx),
        Screen::VideoDir { folder, path } => video::VideoDirScreen(ctx, folder, path),
        Screen::VideoPlay { .. } => {}
        Screen::Downloads => DownloadsScreen(ctx),
        Screen::Settings => SettingsScreen(settings, move |s| on_settings(s), None),
    }
}

kompoz::android_app!(kompoz::platform::App::new(TITLE), App);
