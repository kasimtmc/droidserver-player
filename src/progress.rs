//! İlerleme çubukları: 10 işaretli iz ve güneş simgeli tutamak (Çalıyor ve video sürgüleri, ince çubuklar).

use kompoz::prelude::draw::DrawScope;
use kompoz::prelude::*;
use std::rc::Rc;

/// İzdeki işaretler: %10, %20 … %100.
const MARKS: u32 = 10;
/// Sürgünün güneşi.
const SUN: Dp = Dp(28.0);
/// İnce çubuğun güneşi ve çubuk kalınlığı.
const SMALL_SUN: Dp = Dp(16.0);
const BAR: Dp = Dp(4.0);

/// İşaretleri çizer: dolu kısımdakiler `active`, boştakiler `inactive` renkte; güneşin altına (`sun_x` çevresi
/// `hidden` genişliğinde) düşenler çizilmez.
fn draw_marks(d: &mut DrawScope, fraction: f32, sun_x: f32, hidden: f32, active: Color, inactive: Color, size: f32) {
    let (w, y) = (d.size().width, d.center().y);
    for i in 1..=MARKS {
        let f = i as f32 / MARKS as f32;
        let x = (w * f).min(w - size / 2.0);
        if (x - sun_x).abs() < hidden {
            continue;
        }
        let color = if f <= fraction { active } else { inactive };
        named_args!(d.draw_circle(color, radius = size / 2.0, center = Offset::new(x, y)));
    }
}

/// Güneş tutamaklı, 10 işaretli sürgü (0..1); sürükleme serbest, işaretler yalnızca yol gösterir.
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
    let colors = SliderDefaults.colors();
    let (sun, active, inactive) = (scheme.primary, scheme.on_primary, scheme.on_secondary_container);
    StateSlider(
        state = state,
        on_value_change = on_value_change,
        modifier = modifier,
        on_value_change_finished = on_value_change_finished,
        colors = colors,
        thumb = Some(Rc::new(move |_| {
            VectorIcon(Icons::Filled::WbSunny(), None, modifier = Modifier.size(SUN), tint = sun);
        })),
        track = Some(Rc::new(move |s: SliderState| {
            Box(
                modifier = Modifier.fill_max_width(),
                content_alignment = Alignment::Center,
                content = {
                    named_args!(SliderDefaults.Track(
                        slider_state = s.clone(),
                        colors = colors,
                        draw_stop_indicator = Some(None)
                    ));
                    let s = s.clone();
                    Canvas(Modifier.fill_max_width().height(SUN), move |d: &mut DrawScope| {
                        let f = s.coerced_value_as_fraction();
                        // (iz, sürgü genişliği eksi güneş kadar; güneşin ortası değerde, iki yanında 6 dp boşluk)
                        let hidden = d.to_px(SUN) / 2.0 + d.to_px(Dp(6.0));
                        let size = d.to_px(Dp(4.0));
                        draw_marks(d, f, f * d.size().width, hidden, active, inactive, size);
                    });
                },
            );
        })),
    );
}

/// Güneş uçlu, 10 işaretli ince ilerleme çubuğu (0..1).
#[kompozable]
pub fn SunProgress(progress: f32, #[default(Modifier)] modifier: Modifier) {
    let scheme = MaterialTheme::color_scheme();
    let (sun, filled, track) = (scheme.primary, scheme.primary, scheme.secondary_container);
    let (active, inactive) = (scheme.on_primary, scheme.on_secondary_container);
    let f = progress.clamp(0.0, 1.0);
    BoxWithConstraints(
        modifier = modifier.fill_max_width().height(SMALL_SUN),
        content = move |c: &BoxWithConstraintsScope| {
            let room = c.max_width() - SMALL_SUN;
            Canvas(Modifier.fill_max_size(), move |d: &mut DrawScope| {
                let (w, y) = (d.size().width, d.center().y);
                let half = d.to_px(SMALL_SUN) / 2.0;
                let x = half + (w - 2.0 * half) * f;
                let gap = half + d.to_px(Dp(2.0));
                let bar = d.to_px(BAR);
                if x - gap > 0.0 {
                    named_args!(d.draw_line(
                        filled,
                        Offset::new(0.0, y),
                        Offset::new(x - gap, y),
                        stroke_width = bar,
                        cap = StrokeCap::Round
                    ));
                }
                if x + gap < w {
                    named_args!(d.draw_line(
                        track,
                        Offset::new(x + gap, y),
                        Offset::new(w, y),
                        stroke_width = bar,
                        cap = StrokeCap::Round
                    ));
                }
                draw_marks(d, f, x, gap, active, inactive, bar / 2.0);
            });
            VectorIcon(
                Icons::Filled::WbSunny(),
                None,
                modifier = Modifier.offset(x = room * f).size(SMALL_SUN),
                tint = sun,
            );
        },
    );
}
