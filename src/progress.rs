//! İlerleme çubukları: 10 işaretli iz ve güneş simgeli tutamak (Çalıyor ve video sürgüleri, ince çubuklar).

use kompoz::graphics::material_shapes::MaterialShapes;
use kompoz::prelude::draw::DrawScope;
use kompoz::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

/// İzdeki adımlar: başta ve her %10'da birer nokta (11 nokta, 10 adım).
const MARKS: u32 = 10;
/// Sürgünün güneşi (Material'in 8 köşeli "Sunny" şekli).
const SUN: Dp = Dp(26.0);
/// İnce çubuğun güneşi.
const SMALL_SUN: Dp = Dp(14.0);

/// Güneş: Material'in "Sunny" şekli, `color` renginde.
#[kompozable]
fn Sun(size: Dp, color: Color, #[default(Modifier)] modifier: Modifier) {
    Box(modifier = modifier.size(size).background(color, Arc::new(MaterialShapes::Sunny().to_shape(0))));
}

/// İzi çizer: `from`'dan `to`'ya; dolu kısım (`fraction`'a dek) ince bir çizgi, boş kısım yalnızca noktalar.
/// Dolu kısımdaki noktalar `on_line`, boştakiler `dot` renginde; güneşin altına düşenler çizilmez.
#[allow(clippy::too_many_arguments)]
fn draw_track(d: &mut DrawScope, from: f32, to: f32, fraction: f32, sun: f32, line: Color, on_line: Color, dot: Color) {
    let y = d.center().y;
    let at = |t: f32| from + (to - from) * t;
    let (x, width, radius) = (at(fraction), d.to_px(Dp(4.0)), d.to_px(Dp(1.5)));
    if x > from {
        named_args!(d.draw_line(
            line,
            Offset::new(from, y),
            Offset::new(x, y),
            stroke_width = width,
            cap = StrokeCap::Round
        ));
    }
    for i in 0..=MARKS {
        let t = i as f32 / MARKS as f32;
        let mx = at(t);
        if (mx - x).abs() < sun / 2.0 {
            continue;
        }
        let color = if t <= fraction { on_line } else { dot };
        named_args!(d.draw_circle(color, radius = radius, center = Offset::new(mx, y)));
    }
}

/// Güneş tutamaklı, 10 adım işaretli sürgü (0..1); sürükleme serbest, işaretler yalnızca yol gösterir.
#[kompozable]
pub fn SunSlider(
    value: f32,
    on_value_change: impl Fn(f32) + 'static,
    on_value_change_finished: Option<Rc<dyn Fn()>>,
    #[default(Modifier)] modifier: Modifier,
) {
    let state = remember(|| SliderState::new(value, 0, 0.0..=1.0));
    state.set_value(value);
    let scheme = MaterialTheme::color_scheme();
    let (sun, on_line, dot) = (scheme.primary, scheme.on_primary, scheme.on_surface_variant);
    StateSlider(
        state = state,
        on_value_change = on_value_change,
        modifier = modifier,
        on_value_change_finished = on_value_change_finished,
        thumb = Some(Rc::new(move |_| Sun(SUN, sun))),
        track = Some(Rc::new(move |s: SliderState| {
            // (iz, sürgü genişliği eksi güneş kadar; güneşin ortası değerde)
            Canvas(Modifier.fill_max_width().height(SUN), move |d: &mut DrawScope| {
                let (w, size) = (d.size().width, d.to_px(SUN));
                draw_track(d, 0.0, w, s.coerced_value_as_fraction(), size, sun, on_line, dot);
            });
        })),
    );
}

/// Güneş uçlu, 10 adım işaretli ince ilerleme çubuğu (0..1).
#[kompozable]
pub fn SunProgress(progress: f32, #[default(Modifier)] modifier: Modifier) {
    let scheme = MaterialTheme::color_scheme();
    let (sun, on_line, dot) = (scheme.primary, scheme.on_primary, scheme.on_surface_variant);
    let f = progress.clamp(0.0, 1.0);
    BoxWithConstraints(
        modifier = modifier.fill_max_width().height(SMALL_SUN),
        content = move |c: &BoxWithConstraintsScope| {
            let room = c.max_width() - SMALL_SUN;
            Canvas(Modifier.fill_max_size(), move |d: &mut DrawScope| {
                let (w, size) = (d.size().width, d.to_px(SMALL_SUN));
                draw_track(d, size / 2.0, w - size / 2.0, f, size, sun, on_line, dot);
            });
            Sun(SMALL_SUN, sun, modifier = Modifier.offset(x = room * f));
        },
    );
}
