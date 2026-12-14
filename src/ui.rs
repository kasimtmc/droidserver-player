//! Ekranların ortak parçaları.

use kompoz::coroutines::{Dispatchers, with_context_background};
use kompoz::prelude::*;
use std::future::Future;
use std::rc::Rc;

/// Engelleyen işi (ağ, dosya) arka plandaki iş parçacığında yapar; arayüz beklemez.
pub fn io<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T> {
    with_context_background(Dispatchers::IO, move || async move { f() })
}

/// Yüklenen veri.
#[derive(Clone, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> From<droidserver_player_core::error::Result<T>> for Load<T> {
    fn from(r: droidserver_player_core::error::Result<T>) -> Self {
        match r {
            Ok(v) => Load::Ready(v),
            Err(e) => Load::Failed(e.to_string()),
        }
    }
}

/// İsteğe bağlı yuva (`label`, `supporting_content` …).
pub fn slot(f: impl Fn() + 'static) -> Option<Rc<dyn Fn()>> {
    Some(Rc::new(f))
}

/// Yükleniyor / hata / içerik.
#[kompozable]
pub fn Loaded<T: Clone + PartialEq + 'static>(
    load: Load<T>,
    retry: impl Fn() + 'static,
    content: impl Fn(T) + 'static,
) {
    match load {
        Load::Loading => Box(
            modifier = Modifier.fill_max_size(),
            content_alignment = Alignment::Center,
            content = { IndeterminateCircularProgressIndicator() },
        ),
        Load::Failed(message) => Column(
            modifier = Modifier.fill_max_size().padding(24.dp()),
            vertical_arrangement = Arrangement::spaced_by_aligned(12.dp(), Alignment::CenterVertically),
            horizontal_alignment = Alignment::CenterHorizontally,
            content = {
                Text(message.clone(), color = MaterialTheme::color_scheme().error);
                OutlinedButton(on_click = { retry() }, content = { Text("Yeniden dene") });
            },
        ),
        Load::Ready(v) => content(v),
    }
}

/// Saniyeyi `1:02:03` / `2:03` yapar.
pub fn duration_text(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Ekranın üst çubuğu; [`on_back`] varsa geri düğmesiyle.
#[kompozable]
pub fn Bar(title: String, on_back: Option<Rc<dyn Fn()>>, actions: impl Fn() + 'static) {
    TopAppBar(
        title = { Text(title.clone(), max_lines = 1, overflow = TextOverflow::Ellipsis) },
        navigation_icon = {
            if let Some(back) = on_back.clone() {
                IconButton(
                    on_click = { back() },
                    content = { VectorIcon(Icons::AutoMirrored::Filled::ArrowBack(), Some("Geri".to_string())) },
                );
            }
        },
        actions = { actions() },
    );
}
