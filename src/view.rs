//! Lo que se ve: piezas comunes, la distribución Riel, la portada grande, el buscador y la configuración.

use crate::fiestas;
use crate::api::{self, Source, Tile, Track};
use crate::app::{Act, App, Ask, CLOSING, Field, List, clock};
use crate::{hora, login, medidor};
use crate::player::{self, Item, Phase, Repeat};
use crate::text::{Style, Weight, style};
use crate::fila::queue;
use crate::idioma::tr;
use crate::musica::is_own;
use crate::tf;
use crate::columnas::Room;
use crate::ui::*;
use std::time::Duration;

pub const HOME: &str = "M4 11l8-7 8 7v9h-5.500v-6h-5v6H4z";
pub const HEART: &str = "M12 20S4 15 4 9.200A4.300 4.300 0 0 1 12 7a4.300 4.300 0 0 1 8 2.200C20 15 12 20 12 20z";
pub const PLAY: &str = "M7 4.500v15l12.500-7.500z";
pub const PAUSE: &str = "M6.500 4.500h4v15h-4zM13.500 4.500h4v15h-4z";
pub const NEXT: &str = "M5 5v14l10.500-7zM16.500 5H19v14h-2.500z";
pub const PREV: &str = "M19 5v14L8.500 12zM7.500 5H5v14h2.500z";
pub const MIX: &str = "M3 7h4l10 10h4M18 14l3 3-3 3M3 17h4l2.500-2.500M14.500 9.500 17 7h4M18 4l3 3-3 3";
pub const REPEAT: &str = "M4 12V9.500A3.500 3.500 0 0 1 7.500 6H19M16 3l3 3-3 3M20 12v2.500a3.500 3.500 0 0 1-3.500 3.500H5M8 21l-3-3 3-3";
pub const LENS: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4.500 4.500";
pub const BACK: &str = "M15 5l-7 7 7 7";
pub const NEXT_PAGE: &str = "M9 5l7 7-7 7";
pub const DOWN: &str = "M5 9l7 7 7-7";
pub const SLIDERS: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.500v5M9 14.500v5";
pub const GROW: &str = "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7";
pub const ADD: &str = "M4 7h11M4 12h7M4 17h7M17 12v8M13 16h8";
pub const SILENT: &str = "M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM16 9.500l5 5M21 9.500l-5 5";
pub const FADES: &str = "M3 6c7 0 11 12 18 12M3 18c7 0 11-12 18-12";
pub const PAST: &str = "M12 7.500V12l3 2M4.500 9A8 8 0 1 1 4 12M4 5v4h4";
pub const SOUND: &str = "M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM15.500 9a4.500 4.500 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11";
pub const OUTSIDE: &str = "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6";
pub const GLOBE: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16M4 12h16M12 4c2.500 2.500 3.500 5 3.500 8s-1 5.500-3.500 8c-2.500-2.500-3.500-5-3.500-8s1-5.500 3.500-8";
pub const CHECK: &str = "M5 12.500l4.500 4.500L19 7.500";

pub const CHART: &str = "M5 20v-8M12 20V4M19 20v-5";
pub const PAD: &str = "M7.500 7h9a5 5 0 0 1 4.900 4l.9 4.600a2.300 2.300 0 0 1-4 2L16 15H8l-2.300 2.600a2.300 2.300 0 0 1-4-2L2.600 11A5 5 0 0 1 7.500 7zM8 9.500v3M6.500 11h3M16 11h.01";

pub const DOTS: &str = "M6 12h.01M12 12h.01M18 12h.01";
pub const WINDOW: &str = "M4 5h16v14H4zM12 12h6v5h-6z";
pub const MOON: &str = "M19.500 14.500A8 8 0 1 1 9.500 4.500a6.500 6.500 0 0 0 10 10z";
pub const WAVE: &str = "M4 10v4M8 6v12M12 9v6M16 4v16M20 10v4";
pub const WORDS_ICON: &str = "M4 5h16v11h-9l-4 4v-4H4zM8 9h8M8 12h5";
pub const SPARK: &str = "M12 3.500l2 6.500 6.500 2-6.500 2-2 6.500-2-6.500-6.500-2 6.500-2z";
pub const RENEW: &str = "M19.500 12a7.500 7.500 0 1 1-2.200-5.300M19.500 4v4h-4";
pub const POWER: &str = "M12 4v8M7.500 6.500a7.500 7.500 0 1 0 9 0";

const MINIMIZE: &str = "M5 12h14";
const MAXIMIZE: &str = "M5.500 5.500h13v13h-13z";
const RESTORE: &str = "M5 8.500h10.500V19H5zM8.500 8.500V5H19v10.500h-3.500";
const PANEL: &str = "M4 5h16v14H4zM9.500 5v14";
pub const CLOSE: &str = "M5.500 5.500l13 13M18.500 5.500l-13 13";
/// Windows necesita saber cuál es, para ofrecer los acomodos de Windows 11.
pub const MAXIMIZE_KEY: u64 = 0xce04;

pub const RAIL: f32 = 88.;
pub const RAIL_OPEN: f32 = 290.;
pub const CENTER: u64 = 0xce01;
pub const QUEUE: u64 = 0xce02;
pub const SHELF: u64 = 0xce03;

pub type U = Ui<Act>;

pub const fn n(size: f32) -> Style {
    style(size, Weight::Normal)
}
pub const fn m(size: f32) -> Style {
    style(size, Weight::Medium)
}
/// Los títulos van con las letras algo más juntas.
pub const fn b(size: f32) -> Style {
    Style { size, weight: Weight::Bold, track: -0.032 }
}
pub const ANY: f32 = f32::INFINITY;

pub fn draw(app: &mut App, ui: &mut U) {
    fiestas::dress(app, ui);
    window(app, ui);
    if app.toast.is_some() || app.toast_due() {
        fiestas::toast(app, ui);
        caption(app, ui);
    }
}

fn window(app: &mut App, ui: &mut U) {
    if crate::inicio::covers(app) {
        crate::inicio::draw(app, ui);
        return caption(app, ui);
    }
    if let Some(since) = app.ambient
        && since.elapsed() > Duration::from_millis(1300)
    {
        return crate::ambiente::draw(app, ui, since);
    }
    if ui.theme.glass {
        ui.wall();
    }
    let step = app.step;
    if step == 0 || step > 1 {
        let covered = app.big.as_ref().is_some_and(|b| b.closing.is_none() && b.since.elapsed() > Duration::from_millis(1400));
        if !covered {
            let t = curve(OUT, ui.since(app.layout_since, 0., 0.55));
            let middle = (ui.w / 2., ui.h / 2.);
            ui.group(t, (0., 0.), mix(0.975, 1., t), middle, |ui| match app.account.layout {
                1 => crate::bloques::draw(app, ui),
                2 => crate::escenario::draw(app, ui),
                _ => riel(app, ui),
            });
        }
        if app.big.is_some() {
            big(app, ui);
        }
        fiestas::air(app, ui);
        if app.looks.is_some() {
            looks(app, ui);
        }
        if app.finder.is_some() {
            finder(app, ui);
        }
        crate::fila::draw(app, ui);
        banner(app, ui);
        crate::arrastre::draw(app, ui);
        crate::dispositivos::picker(app, ui);
        rail_menu(app, ui);
        crate::orden::menu(app, ui);
        crate::menu::draw(app, ui);
        crate::menu::ask(app, ui);
        crate::menu::permission(app, ui);
        crate::cambios::draw(app, ui);
    }
    if step != 0 {
        setup(app, ui);
    }
    notice(app, ui);
    updating(app, ui);
    crate::inicio::draw(app, ui);
    caption(app, ui);
    crate::ayudas::draw(app, ui);
    if let Some(since) = app.ambient {
        crate::ambiente::draw(app, ui, since);
    }
}

/// Alto de la franja de arriba, que sirve para arrastrar la ventana.
const GRIP: f32 = 22.;

/// Minimizar, maximizar y cerrar, dibujados sobre lo que haya.
fn caption(app: &App, ui: &mut U) {
    let th = ui.theme;
    ui.block(rect(0., 0., ui.w, GRIP));
    let (w, h) = (44., 28.);
    // En Riel quedan encima de la portada.
    let over_cover = app.account.layout == 0 && app.now.item.is_some() && app.big.is_none();
    let c = if over_cover || app.step != 0 && !th.light { rgb(0xffffff) } else { th.tx };
    let middle = if app.maximized { RESTORE } else { MAXIMIZE };
    for (i, icon) in [MINIMIZE, middle, CLOSE].into_iter().enumerate() {
        let r = rect(ui.w - w * (3 - i) as f32, 0., w, h);
        let key = if i == 1 { MAXIMIZE_KEY } else { id(("ventana", i)) };
        let hot = ui.hit(key, r, Act::Window(i as u8));
        ui.named(key);
        let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
        let back = if i == 2 { rgb(0xd93a35) } else { fade(if over_cover { rgb(0xffffff) } else { th.tx }, 0.16) };
        ui.fill(r, 0., fade(back, on));
        let c = if i == 2 { blend(c, rgb(0xffffff), on) } else { c };
        ui.icon(icon, r.center().0, r.center().1, 16., 1.9, c);
    }
}

// ---------- Piezas ----------

/// Botón redondo con ícono. Devuelve si el mouse está encima.
#[allow(clippy::too_many_arguments)]
pub fn button<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, size: f32, icon: &'static str, icon_size: f32, line: f32, c: Color, back: Option<Color>, act: A) -> bool {
    let name = id((icon, x as i32, y as i32));
    let area = rect(x - size / 2., y - size / 2., size, size);
    let hot = ui.hit(name, area, act);
    ui.named(name);
    let on = ui.ease(name, f32::from(u8::from(hot)), 16.);
    let push = ui.ease(name ^ 0x99, if ui.is_pressed(name) { 0.92 } else { 1. }, 24.);
    ui.group(1., (0., 0.), push, (x, y), |ui| {
        if let Some(back) = back {
            if ui.theme.glass { ui.card(area, size / 2., back) } else { ui.fill(area, size / 2., back) }
        }
        ui.fill(area, size / 2., fade(ui.theme.ov, on));
        ui.icon(icon, x, y, icon_size, line, c);
    });
    hot
}

/// Botón verde de reproducir.
pub fn go(ui: &mut U, name: u64, x: f32, y: f32, size: f32, icon: &'static str, act: Act) {
    let area = rect(x - size / 2., y - size / 2., size, size);
    let hot = ui.hit(name, area, act);
    ui.named(name);
    let goal = if ui.is_pressed(name) { 0.95 } else if hot { 1.07 } else { 1. };
    let k = ui.ease(name, goal, 18.);
    ui.liquid(name, area.scaled(k), hot, ui.theme.g);
    ui.icon(icon, x + if icon == PLAY { size * 0.02 } else { 0. }, y, size * 0.43, 0., ui.theme.on);
}

/// Botón con texto. `strong` es el verde.
pub fn pill<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, h: f32, text: &str, icon: Option<&'static str>, strong: bool, act: A) -> f32 {
    let st = if strong { Style { weight: Weight::Bold, ..m(16.) } } else { m(16.) };
    let extra = if icon.is_some() { 32. } else { 0. };
    let w = ui.measure(text, st) + 48. + extra - if icon.is_some() { 6. } else { 0. };
    let area = rect(x, y, w, h);
    let name = id((text, x as i32, y as i32));
    let hot = ui.hit(name, area, act);
    let on = ui.ease(name, f32::from(u8::from(hot)), 16.);
    let c = if strong { ui.theme.on } else { ui.theme.tx };
    let k = if strong { 1. + on * 0.03 } else { 1. };
    ui.group(1., (0., 0.), k, area.center(), |ui| {
        if strong {
            ui.fill(area, h / 2., ui.theme.g);
        } else {
            if ui.theme.glass { ui.card(area, h / 2., ui.theme.s2) } else { ui.fill(area, h / 2., ui.theme.s2) }
            ui.fill(area, h / 2., fade(ui.theme.ov, on));
        }
        let mut at = x + 24.;
        if let Some(icon) = icon {
            ui.icon(icon, at + 7., y + h / 2., 22., if icon == PLAY { 0. } else { 1.8 }, c);
            at += extra - 6.;
        }
        ui.write(at, y + h / 2., text, st, c, ANY);
    });
    w
}

/// Barritas que suben y bajan al lado de lo que suena.
pub fn bars(ui: &mut U, x: f32, y: f32, h: f32, c: Color, playing: bool) {
    let time = ui.time;
    let heard = if playing { medidor::levels() } else { None };
    ui.quick |= heard.is_some();
    for (i, speed) in [7.5, 5.2, 9.].into_iter().enumerate() {
        let level = match heard {
            Some(l) => 0.2 + 0.8 * l[i * 2],
            None if playing => 0.62 + 0.38 * (time * speed + i as f32 * 1.7).sin(),
            None => 0.35,
        };
        let tall = h * level;
        ui.fill(rect(x - 6.5 + i as f32 * 5., y + h / 2. - tall, 3., tall), 1.5, c);
    }
    ui.idle |= playing;
}

/// Barra de avance o de volumen, de `at` entre 0 y 1.
pub fn track_bar(ui: &mut U, area: Rect, at: f32, slide: Slide, thick: f32, knob: bool) {
    let name = id(("barra", slide_name(slide), area.x as i32, area.y as i32));
    let hot = ui.slider(name, rect(area.x - 4., area.y, area.w + 8., area.h), slide);
    let on = ui.ease(name, f32::from(u8::from(hot)), 16.);
    let h = thick + 3. * on;
    let y = area.y + (area.h - h) / 2.;
    ui.fill(rect(area.x, y, area.w, h), h / 2., ui.theme.tr);
    if at > 0. {
        ui.fill(rect(area.x, y, (area.w * at).max(h), h), h / 2., ui.theme.g);
    }
    let dot = if knob { 7. } else { 7. * on };
    if dot > 0.5 {
        let x = area.x + (area.w * at).clamp(0., area.w);
        ui.fill(rect(x - dot, area.y + area.h / 2. - dot, dot * 2., dot * 2.), dot, ui.theme.g);
    }
    if slide == Slide::Volume && ui.sliding(name) {
        ui.tip = Some(((area.x + area.w * at.clamp(0., 1.), area.y + area.h / 2. - 13.), format!("{} %", (at * 100.).round())));
    }
}

pub fn slide_name(s: Slide) -> u64 {
    match s {
        Slide::Seek => 1,
        Slide::Volume => 2,
        Slide::Glass => 3,
        Slide::Size => 4,
        Slide::Fade => 5,
        Slide::Scroll(i) => i,
    }
}

pub fn progress(app: &App, ui: &mut U, area: Rect) {
    let total = app.now.item.as_ref().map_or(0, |i| i.ms);
    let at = if total == 0 { 0. } else { app.now.position_ms() as f32 / total as f32 };
    let on = ui.ease(id(("ondas", area.x as i32, area.y as i32)), f32::from(u8::from(app.now.playing && !app.account.waves_off)), 6.);
    if on > 0.01 {
        // Como las del instalador: barras finas que nacen de la barra y suben con la música.
        let tall = if area.h < 19. { 10. } else { 21. };
        let (low, head) = (area.y + area.h / 2., area.x + area.w * at);
        let up = rect(area.x, low - tall, area.w, tall);
        let g = ui.theme.g;
        horizon(app, ui, up, 5., on, |x, _| fade(g, if x < head { 0.85 } else { 0.22 }));
    }
    track_bar(ui, area, at, Slide::Seek, 5., false);
}

/// El horizonte de barras al pie de la ventana, detrás de lo demás.
pub fn skyline(app: &App, ui: &mut U, on: f32) {
    let g = ui.theme.g;
    let area = rect(0., ui.h - 96., ui.w, 96.);
    horizon(app, ui, area, ui.w / 60., on, |_, side| fade(g, on * mix(0.07, 0.26, side)));
}

/// Qué tan alta va cada barra de una onda en movimiento, de 0 a 1.
pub fn swell(time: f32, k: f32) -> f32 {
    let wave = (time * 1.7 + k * 0.42).sin() * 0.5 + (time * 2.9 - k * 0.23).sin() * 0.3 + (time * 0.8 + k * 1.1).sin() * 0.2;
    0.5 + 0.5 * wave
}

/// Barras de sonido apoyadas en el borde de abajo de `area`. Suben con el volumen real de la
/// música; si Windows no lo cuenta, se mecen solas. `paint` recibe el lugar y la distancia al medio.
pub fn horizon(app: &App, ui: &mut U, area: Rect, each: f32, on: f32, paint: impl Fn(f32, f32) -> Color) {
    let heard = if app.now.playing { medidor::levels() } else { None };
    (ui.idle, ui.quick) = (true, ui.quick || heard.is_some());
    let time = ui.time;
    let loud = heard.map_or(0.45, |l| l[..5].iter().sum::<f32>() / 5.);
    let loud = ui.ease(id(("fuerza", area.x as i32, area.y as i32)), loud, 9.);
    let count = (area.w / each) as usize;
    for i in 0..count {
        let side = ((i as f32 + 0.5) / count as f32 * 2. - 1.).abs();
        // Cada golpe sale del medio y se va hacia las puntas.
        let far = side * 22.;
        let hit = heard.map_or(loud, |l| mix(l[far as usize], l[far as usize + 1], far.fract()));
        // La onda se ve siempre; la música la hace crecer.
        let force = 0.38 + 0.22 * loud + 0.4 * hit;
        let h = area.h * on * (0.08 + 0.92 * swell(time, i as f32) * force);
        let x = area.x + (i as f32 + 0.5) * each;
        let thick = (each * 0.6).clamp(3., 15.);
        ui.fill(rect(x - thick / 2., area.bottom() - h, thick, h + 2.), (thick / 2.).min(3.), paint(x, side));
    }
}

pub fn volume(app: &App, ui: &mut U, right: f32, y: f32, w: f32) {
    let (icon, c) = if app.now.volume == 0 { (SILENT, ui.theme.mu) } else { (SOUND, ui.theme.t2) };
    button(ui, right - w - 22., y, 34., icon, 20., 1.8, c, None, Act::Mute);
    track_bar(ui, rect(right - w, y - 12., w, 24.), f32::from(app.now.volume) / 100., Slide::Volume, 5., true);
}

pub fn transport(app: &App, ui: &mut U, x: f32, y: f32, size: f32, gap: f32) {
    let t = ui.theme;
    let a = size / 2. + gap + 23.;
    let far = a + 23. + gap + 22.;
    let mix = if app.now.shuffle { t.g } else { t.t2 };
    button(ui, x - far, y, 44., MIX, 20., 1.8, mix, None, Act::Shuffle);
    button(ui, x - a, y, 46., PREV, 24., 0., t.tx, None, Act::Previous);
    let icon = if app.now.playing { PAUSE } else { PLAY };
    go(ui, id(("tocar", x as i32, y as i32)), x, y, size, icon, Act::Toggle);
    button(ui, x + a, y, 46., NEXT, 24., 0., t.tx, None, Act::Next);
    let on = app.now.repeat != Repeat::Off;
    button(ui, x + far, y, 44., REPEAT, 20., 1.8, if on { t.g } else { t.t2 }, None, Act::Repeat);
    if app.now.repeat == Repeat::Track {
        ui.fill(rect(x + far + 5., y - 14., 13., 13.), 6.5, t.g);
        ui.label(x + far + 11.5, y - 7.5, "1", m(9.), t.on, ANY, Align::Center);
    }
}

pub fn heart(app: &App, ui: &mut U, x: f32, y: f32, size: f32, icon: f32, uri: &str, quiet: Color) {
    if is_own(uri) {
        return;
    }
    let on = app.liked(uri);
    let name = id(("corazon", uri, x as i32, y as i32));
    // Al marcarla late y se llena de abajo hacia arriba, como una gota.
    let beat = ui.ease(name, f32::from(u8::from(on)), 5.);
    let k = 1. + (beat * (1. - beat)) * 1.4 * f32::from(u8::from(on));
    ui.group(1., (0., 0.), k, (x, y), |ui| {
        let full = beat > 0.995;
        let line = if full { 0. } else { 1.8 };
        let c = blend(quiet, ui.theme.g, beat);
        button(ui, x, y, size, HEART, icon, line, c, None, Act::Like(uri.to_owned()));
        if !full && beat > 0.01 {
            ui.filled(HEART, x, y, icon, beat, ui.theme.g);
        }
    });
}

/// Texto que lleva a otro lado: se aclara y se subraya al señalarlo. Devuelve su ancho.
#[allow(clippy::too_many_arguments)]
pub fn link(ui: &mut U, key: u64, x: f32, y: f32, text: &str, st: Style, c: Color, room: f32, act: Act, lift: Option<Act>) -> f32 {
    if text.is_empty() || room <= 4. {
        return 0.;
    }
    let wide = ui.measure(text, st).min(room);
    let hot = ui.hit(key, rect(x - 2., y - st.size * 0.72, wide + 4., st.size * 1.44), act);
    if let Some(lift) = lift {
        ui.grip(key, lift);
    }
    let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
    let c = blend(c, ui.theme.tx, on);
    let wide = ui.write(x, y, text, st, c, room);
    ui.fill(rect(x, (y + st.size * 0.56).round(), wide, 1.), 0., fade(c, 0.8 * on));
    wide
}

/// Los artistas de una canción, cada uno con su página. Devuelve su ancho.
#[allow(clippy::too_many_arguments)]
pub fn credits(ui: &mut U, key: u64, x: f32, y: f32, t: &Track, st: Style, c: Color, room: f32, lift: Option<Act>) -> f32 {
    if t.crew.is_empty() {
        // La música propia no tiene páginas.
        return ui.write(x, y, &t.artists, st, c, room);
    }
    let mut at = 0.;
    for (i, (uri, name)) in t.crew.iter().enumerate() {
        if i > 0 {
            at += ui.write(x + at, y, ",", st, c, room - at) + st.size * 0.28;
        }
        // Un nombre cortado a dos letras no dice nada.
        if i > 0 && room - at < 28. {
            break;
        }
        at += link(ui, id((key, "artista", i)), x + at, y, name, st, c, room - at, Act::Open(artist_tile(uri, name, &t.cover)), lift.clone());
    }
    at
}

pub fn artist_tile(uri: &str, name: &str, cover: &str) -> Tile {
    Tile { uri: uri.into(), name: name.into(), note: tr("Artista").into(), cover: cover.into(), ..Tile::default() }
}

pub fn album_tile(t: &Track) -> Tile {
    Tile { uri: t.album_uri.clone(), name: t.album.clone(), note: t.artists.clone(), cover: t.cover.clone(), ..Tile::default() }
}

/// El nombre del álbum, que lleva a su página si es de Spotify.
#[allow(clippy::too_many_arguments)]
pub fn album_link(ui: &mut U, key: u64, x: f32, y: f32, t: &Track, st: Style, c: Color, room: f32, lift: Option<Act>) -> f32 {
    if t.album_uri.is_empty() {
        return ui.write(x, y, &t.album, st, c, room);
    }
    link(ui, id((key, "álbum")), x, y, &t.album, st, c, room, Act::Open(album_tile(t)), lift)
}

/// Artistas y álbum de lo que suena, y dónde suena si no es en esta PC.
#[allow(clippy::too_many_arguments)]
pub fn who(app: &App, ui: &mut U, item: &Item, x: f32, y: f32, st: Style, c: Color, room: f32) {
    let t = as_track(item);
    let key = id(("quién", st.size as i32));
    let mut at = match &app.away {
        Some(a) => ui.write(x, y, &format!("{} ", tf!("En {}:", a.device.name)), st, c, room) + st.size * 0.28,
        None => 0.,
    };
    at += credits(ui, key, x + at, y, &t, st, c, room - at, None);
    if !t.album.is_empty() && room - at > 40. {
        at += st.size * 0.28;
        at += ui.write(x + at, y, "·", st, c, room - at) + st.size * 0.28;
        album_link(ui, key, x + at, y, &t, st, c, room - at, None);
    }
}

/// Lo que suena, como canción de una lista.
pub fn as_track(i: &Item) -> Track {
    Track {
        uri: i.uri.clone(),
        name: i.name.clone(),
        artists: i.artists.clone(),
        album: i.album.clone(),
        album_uri: i.album_uri.clone(),
        artist: i.artist.clone(),
        crew: i.crew.clone(),
        cover: i.cover.clone(),
        ms: i.ms,
        ..Track::default()
    }
}

/// Fila de canción: número, tapa, nombre, disco, cola, corazón y duración.
pub fn song(app: &App, ui: &mut U, area: Rect, list: List, i: usize, t: &Track, columns: Room) {
    let th = ui.theme;
    let name = id(("fila", i, &t.uri, list as u8));
    let hot = ui.over(area) && ui.slide.is_none() && app.menu.is_none() && app.picker.is_none();
    let on = ui.ease(name, f32::from(u8::from(hot)), 16.);
    let now = app.now.item.as_ref().is_some_and(|n| n.uri == t.uri || (!t.album.is_empty() && n.name == t.name && n.artists == t.artists && n.album == t.album));
    let mine = list == List::View;
    let picked = mine && app.picks.contains(&i);
    let chosen = ui.ease(name ^ 0x51, f32::from(u8::from(picked)), 18.);
    ui.fill(area, 12., fade(th.ov, on));
    if chosen > 0.01 {
        // Las elegidas seguidas se ven como un solo bloque.
        ui.fill(rect(area.x, area.y + 1., area.w, area.h - 2.), 12., fade(th.g, 0.15 * chosen));
        ui.fill(rect(area.x, area.y + 12., 3., area.h - 24.), 1.5, fade(th.g, chosen));
    }
    ui.grip(name, Act::Drag(list, i));
    ui.grip(name ^ 2, Act::Drag(list, i));
    let carried = mine && app.drag.as_ref().is_some_and(|d| d.rows.contains(&i));
    let see = ui.ease(name ^ 0x52, if carried { 0.35 } else { 1. }, 16.);
    if see < 1. {
        return ui.group(see, (0., 0.), 1., (0., 0.), |ui| line(app, ui, area, (list, i, name), t, columns, (hot, on, now)));
    }
    line(app, ui, area, (list, i, name), t, columns, (hot, on, now));
}

fn line(app: &App, ui: &mut U, area: Rect, (list, i, name): (List, usize, u64), t: &Track, columns: Room, (hot, on, now): (bool, f32, bool)) {
    let th = ui.theme;
    let y = area.y + area.h / 2.;
    // La fila entera agranda la portada; el número solo la hace sonar.
    ui.hit(name, area, Act::Song(list, i, true));
    ui.context(area, Act::Menu(t.clone(), list == List::View));
    let quiet = ui.hit(name ^ 2, rect(area.x + 6., y - 22., 44., 44.), Act::Song(list, i, false));
    if hot {
        ui.icon(PLAY, area.x + 28., y, 20., 0., th.g);
        if quiet {
            ui.stroke(rect(area.x + 8., y - 20., 40., 40.), 20., 1.5, fade(th.g, 0.7));
        }
    } else if now {
        bars(ui, area.x + 28., y, 16., th.g, app.now.playing);
    } else {
        ui.label(area.x + 28., y, &(i + 1).to_string(), n(15.), th.mu, ANY, Align::Center);
    }
    let art = rect(area.x + 58., y - 23., 46., 46.).scaled(1. + 0.1 * on);
    ui.cover(art, 5., &t.cover, 0);
    let end = area.right() - 12.;
    let dots = area.w > 560.;
    let [left, second, third, right] = crate::columnas::columns(area, columns);
    let room = second - left;
    let lift = || Some(Act::Drag(list, i));
    let c = if now { th.g } else { th.tx };
    ui.write(left, y - 10., &t.name, m(16.), c, room - 14.);
    credits(ui, name, left, y + 12., t, n(14.), th.mu, room - 14., lift());
    if columns != Room::Title {
        if t.at > 0 {
            ui.write(second, y, &hora::label(t.at), n(14.), th.mu, right - second);
        } else {
            album_link(ui, name, second, y, t, n(14.), th.mu, third - second - 10., lift());
        }
    }
    if columns == Room::Added {
        crate::columnas::added(ui, third, y, t, right - third - 6.);
    }
    if on > 0.01 {
        ui.group(on, (0., 0.), 1., (0., 0.), |ui| {
            button(ui, end - 122., y, 44., ADD, 19., 1.8, th.tx, None, Act::Enqueue(t.clone()));
            if dots {
                button(ui, end - 166., y, 44., DOTS, 20., 2.8, th.tx, None, Act::Menu(t.clone(), list == List::View));
            }
        });
    }
    if hot || app.liked(&t.uri) {
        heart(app, ui, end - 74., y, 44., 19., &t.uri, th.mu);
    }
    ui.label(end, y, &clock(t.ms), n(14.), th.mu, ANY, Align::Right);
}

/// Portada de lo que suena, con la salida de la anterior.
pub fn playing_cover(app: &App, ui: &mut U, r: Rect, radius: f32, tier: usize, ramp: [f32; 4]) {
    let item = app.now.item.clone().unwrap_or_default();
    ui.context(r, Act::Menu(as_track(&item), false));
    let Some(s) = app.swap.as_ref().filter(|s| s.since.elapsed() < Duration::from_millis(1000)) else {
        ui.picture(r, radius, &item.cover, tier, 1., ramp);
        return;
    };
    let side = if s.ahead { 1. } else { -1. };
    let out = curve([0.4, 0., 0.8, 0.5], ui.since(s.since, 0., 0.45));
    let come = curve([0.22, 1., 0.3, 1.], ui.since(s.since, 0.1, 0.7));
    ui.clipped(r, radius, |ui| {
        ui.group(1. - out, (-side * out * r.w, 0.), mix(1., 0.86, out), r.center(), |ui| {
            ui.picture(r, radius, &s.old, tier, 1., ramp);
        });
        ui.group(come, (side * (1. - come) * r.w, 0.), mix(0.86, 1., come), r.center(), |ui| {
            ui.picture(r, radius, &item.cover, tier, 1., ramp);
        });
    });
}

// ---------- Riel ----------

pub fn riel(app: &mut App, ui: &mut U) {
    let side = (ui.w * 0.278).clamp(330., 400.);
    // Abierta a propósito le saca lugar a lo demás; si no, pasa por encima.
    let left = ui.ease(id("riel fijo"), if rail_fixed(app, ui) { RAIL_OPEN } else { RAIL }, 11.);
    let center = rect(left, 0., ui.w - left - side, ui.h);
    middle(app, ui, center);
    aside(app, ui, rect(ui.w - side, 0., side, ui.h));
    rail(app, ui);
}

/// Esa columna es de la barra lateral.
pub fn on_rail(app: &App, ui: &U, x: f32) -> bool {
    app.account.layout == 0 && app.step == 0 && app.big.is_none() && x < mix(RAIL, RAIL_OPEN, ui.peek(id("riel")))
}

/// La barra quedó abierta, y hay lugar para eso.
fn rail_fixed(app: &App, ui: &U) -> bool {
    app.account.rail == 1 && ui.w >= 1240.
}

pub fn middle(app: &mut App, ui: &mut U, area: Rect) {
    let th = ui.theme;
    let (x, w) = (area.x + 32., area.w - 64.);
    let body = rect(area.x, 84., area.w, area.h - 84.);
    let key = CENTER ^ id((app.view.place.title.as_str(), app.history.len()));
    let t = curve(OUT, ui.since(app.view.since, 0., 0.5));
    let mut end = false;
    ui.scroll(key, body, |ui, at| {
        let mut total = 0.;
        ui.group(t, (0., (1. - t) * 30.), 1., (0., 0.), |ui| {
            let top = body.y + 18. - at;
            total = match &app.view.place.source {
                None => home(app, ui, x, top, w),
                Some(_) => page(app, ui, x, top, w, body, Head::Full),
            } - top + 58.;
        });
        end = app.view.next.is_some() && !app.view.loading;
        total
    });
    if end && more_wanted(app, ui, key) {
        app.fetch();
    }

    // Barra de arriba.
    let y = 46.;
    back(app, ui, x + 22., y);
    search_bar(ui, rect(x + 56. + STEP, y - 22., w - 164. - STEP, 44.));
    avatar(app, ui, x + w - 74., y);
    button(ui, x + w - 22., y, 44., SLIDERS, 20., 1.8, th.tx, Some(th.s2), Act::Looks);
}

/// Foto de la cuenta, que abre el perfil.
pub fn avatar(app: &App, ui: &mut U, x: f32, y: f32) {
    let th = ui.theme;
    let r = rect(x - 22., y - 22., 44., 44.);
    let here = app.view.place.source == Some(Source::Profile);
    if app.profile.photo.is_empty() {
        button(ui, x, y, 44., crate::menu::PERSON, 20., 1.8, th.tx, Some(th.s2), Act::Profile);
    } else {
        let hot = ui.hit(id("perfil"), r, Act::Profile);
        ui.named(id("perfil"));
        let on = ui.ease(id("perfil"), f32::from(u8::from(hot)), 16.);
        ui.cover(r, 22., &app.profile.photo, 0);
        ui.fill(r, 22., fade(th.ov, on));
    }
    if here {
        ui.stroke(r, 22., 2., th.g);
    }
}

/// Botón para cambiar el nombre o la foto, que solo se puede en Spotify.
pub fn edit_profile(app: &App, ui: &mut U, x: f32, y: f32) -> f32 {
    let url = format!("https://open.spotify.com/user/{}", api::encode(&app.profile.id));
    pill(ui, x, y, 54., tr("Editar en Spotify"), Some(OUTSIDE), false, Act::Web(url))
}

/// Cuadrícula de portadas. Devuelve hasta dónde llega.
fn grid(ui: &mut U, group: &str, x: f32, y: f32, w: f32, tiles: &[&Tile], cols: usize) -> f32 {
    let each = (w - 16. * (cols - 1) as f32) / cols as f32;
    for (i, tile) in tiles.iter().enumerate() {
        let r = rect(x + (i % cols) as f32 * (each + 16.), y + (i / cols) as f32 * (each + 74.), each, each + 62.);
        if ui.visible(r) {
            square_tile(ui, group, r, tile);
        }
    }
    y + tiles.len().div_ceil(cols) as f32 * (each + 74.) + 10.
}

/// Un grupo con título, que empieza mostrando una fila.
fn group(app: &App, ui: &mut U, x: f32, y: f32, w: f32, name: &'static str, tiles: &[&Tile]) -> f32 {
    if tiles.is_empty() {
        return y;
    }
    let cols = (w / 170.).floor().max(3.) as usize;
    heading(ui, x, y + 14., name);
    let open = app.view.unfolded.contains(&name);
    if tiles.len() > cols {
        let text = if open { tr("Ver menos").to_owned() } else { tf!("Ver {}", tiles.len()) };
        let wide = ui.measure(&text, m(15.)) + 32.;
        chip(ui, x + w - wide, y - 5., &text, None, Act::Unfold(name));
    }
    let shown = if open { tiles.len() } else { tiles.len().min(cols) };
    grid(ui, name, x, y + 46., w, &tiles[..shown], cols) + 8.
}

pub fn search_bar(ui: &mut U, bar: Rect) {
    let th = ui.theme;
    let y = bar.y + bar.h / 2.;
    let hot = ui.hit(id("buscar"), bar, Act::Search);
    let on = ui.ease(id("buscar"), f32::from(u8::from(hot)), 16.);
    if th.glass { ui.card(bar, 22., th.s2) } else { ui.fill(bar, 22., th.s2) }
    ui.fill(bar, 22., fade(th.ov, on * 0.7));
    ui.icon(LENS, bar.x + 27., y, 18., 1.8, th.t2);
    ui.write(bar.x + 48., y, tr("Buscar"), n(15.), th.t2, ANY);
    if bar.w > 200. {
        key_hint(ui, bar.right() - 10., y, "Ctrl K");
    }
}

pub fn back(app: &App, ui: &mut U, x: f32, y: f32) {
    for (i, (can, icon, act)) in [(!app.history.is_empty(), BACK, Act::Back), (!app.future.is_empty(), NEXT_PAGE, Act::Ahead)].into_iter().enumerate() {
        let a = ui.ease(id(("volver", i)), if can { 1. } else { 0.35 }, 12.);
        ui.group(a, (0., 0.), 1., (0., 0.), |ui| {
            let (c, under) = (ui.theme.tx, ui.theme.s2);
            let at = x + i as f32 * STEP;
            if can {
                button(ui, at, y, 44., icon, 20., 1.8, c, Some(under), act);
            } else {
                // Apagado no responde al mouse.
                ui.fill(rect(at - 22., y - 22., 44., 44.), 22., under);
                ui.icon(icon, at, y, 20., 1.8, c);
            }
        });
    }
}

/// Lo que ocupa el botón de ir hacia adelante, al lado del de volver.
pub const STEP: f32 = 48.;

/// Cuánto dura lo que suena, o cuánto falta.
pub fn length(app: &App, ms: u64) -> String {
    if app.account.remain { format!("-{}", clock(ms.saturating_sub(app.now.position_ms()))) } else { clock(ms) }
}

/// Lo mismo, y al tocarlo pasa de una cosa a la otra. Devuelve su ancho.
pub fn total(app: &App, ui: &mut U, x: f32, y: f32, ms: u64, st: Style, c: Color, align: Align) -> f32 {
    let text = length(app, ms);
    let w = ui.measure(&text, st);
    let left = if matches!(align, Align::Right) { x - w } else { x };
    let r = rect(left - 8., y - st.size * 0.9, w + 16., st.size * 1.8);
    let key = id(("duración", x as i32, y as i32));
    let hot = ui.hit(key, r, Act::Remain);
    ui.named(key);
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    if on > 0.01 {
        ui.fill(r, r.h / 2., fade(ui.theme.ov, on));
        ui.stroke(r, r.h / 2., 1., fade(ui.theme.tx, 0.28 * on));
    }
    ui.write(left, y, &text, st, blend(c, ui.theme.tx, on), ANY);
    w
}

/// Al pasar por la imagen de una lista propia, ofrece cambiarla. `low`: dónde termina lo que queda libre.
pub fn cover_edit(app: &App, ui: &mut U, art: Rect, radius: f32, low: f32) {
    let Some(tile) = app.shown_list().filter(|t| app.own(t)).cloned() else { return };
    let free = rect(art.x, art.y, art.w, low - art.y);
    let key = id("cambiar imagen");
    let hot = ui.hit(key, free, Act::Picture(tile));
    let on = ui.ease(key, f32::from(u8::from(hot)), 14.);
    if on < 0.01 {
        return;
    }
    let (x, y) = free.center();
    ui.group(on, (0., 0.), 1., (0., 0.), |ui| {
        ui.fill(art, radius, rgba(0x0000009c));
        ui.icon(crate::menu::PICTURE, x, y - 16., 46., 1.5, rgb(0xffffff));
        ui.label(x, y + 28., tr("Cambiar imagen"), m(16.), rgb(0xffffff), art.w - 16., Align::Center);
    });
}

/// Al pasar por el título de una lista propia, un lápiz para cambiarle el nombre. `end`: dónde termina el último renglón.
pub fn title_edit(app: &App, ui: &mut U, area: Rect, end: f32, y: f32, size: f32) {
    let Some(tile) = app.shown_list().filter(|t| app.own(t)).cloned() else { return };
    let key = id("cambiar nombre");
    let hot = ui.hit(key, area, Act::Ask(crate::app::Ask::Rename(tile)));
    ui.named(key);
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    if on > 0.01 {
        let (x, c) = (end.min(area.right() - size * 0.6), ui.theme.tx);
        ui.group(on, ((1. - on) * -8., 0.), 1., (0., 0.), |ui| {
            // Si el título llega hasta el borde, el lápiz va encima, sobre un fondo.
            ui.fill(rect(x - size * 0.75, y - size * 0.75, size * 1.5, size * 1.5), size * 0.75, ui.theme.s2);
            ui.icon(crate::menu::PENCIL, x, y, size, 1.7, c);
        });
    }
}

pub fn key_hint(ui: &mut U, right: f32, y: f32, text: &str) {
    let w = ui.measure(text, n(13.)) + 16.;
    ui.fill(rect(right - w, y - 12., w, 24.), 6., ui.theme.ov);
    ui.write(right - w + 8., y, text, n(13.), ui.theme.mu, ANY);
}

pub fn heading(ui: &mut U, x: f32, y: f32, text: &str) {
    ui.write(x, y, text, b(24.), ui.theme.tx, ANY);
}

pub fn home(app: &App, ui: &mut U, x: f32, top: f32, w: f32) -> f32 {
    let th = ui.theme;
    let mut y = top;
    let end = x + ui.write(x, y + 25., tr("Vuelve a escuchar"), Style { track: -0.035, ..b(40.) }, th.tx, w);
    fiestas::by_title(ui, end + 18., y + 41., 34.);
    y += 70.;
    let lib = &app.library;
    let some = if lib.recent.len() >= 4 || lib.albums.is_empty() { &lib.recent } else { &lib.albums };
    let count = some.len().min(((w / 110.) as usize).clamp(4, 8));
    if count > 0 {
        strip(app, ui, rect(x, y, w, 330.), &some[..count]);
    } else if lib.ready {
        ui.card(rect(x, y, w, 330.), 12., th.sf);
        ui.label(x + w / 2., y + 165., tr("Todavía no escuchaste nada. Busca una canción arriba."), n(16.), th.mu, w - 40., Align::Center);
    } else {
        // Mientras carga se ve el lugar que va a ocupar.
        ui.fill(rect(x, y, w, 330.), 12., fade(th.ov, 0.5));
    }
    y += 366.;
    if lib.ready {
        heading(ui, x, y + 14., tr("Tus listas"));
        crate::menu::new_list(app, ui, x + w, y + 14.);
        y += 46.;
        let cols = if w > 800. { 3 } else { 2 };
        let each = (w - 12. * (cols - 1) as f32) / cols as f32;
        for (i, tile) in lib.lists.iter().take(cols).enumerate() {
            wide_tile(ui, rect(x + i as f32 * (each + 12.), y, each, 104.), tile);
        }
        y += if lib.lists.is_empty() { 10. } else { 140. };
    }
    if !lib.liked.is_empty() {
        heading(ui, x, y + 14., tr("Me gusta"));
        y += 40.;
        for (i, t) in lib.liked.iter().take(5).enumerate() {
            let r = rect(x, y, w, 64.);
            if ui.visible(r) {
                song(app, ui, r, List::Liked, i, t, Room::of(w, false));
            }
            y += 64.;
        }
    }
    y
}

/// Tira de portadas: la que está bajo el mouse se abre y las demás ceden lugar.
pub fn strip(app: &App, ui: &mut U, area: Rect, tiles: &[Tile]) {
    let gap = 8.;
    let over = ui.over(area) && ui.slide.is_none();
    let now = app.now.item.as_ref().map(|i| i.album.clone()).unwrap_or_default();
    // El ancho de cada una sale del cuadro anterior, así el mouse elige sobre lo que se ve.
    let old: Vec<f32> = (0..tiles.len()).map(|i| ui.peek(id(("tira", i)))).collect();
    let free = area.w - gap * (tiles.len() - 1) as f32;
    let total: f32 = old.iter().map(|g| 1. + 3.6 * g).sum();
    let mut x = area.x;
    let mut chosen = 0;
    for (i, g) in old.iter().enumerate() {
        let w = free * (1. + 3.6 * g) / total;
        if over && ui.mouse.0 >= x - gap / 2. && ui.mouse.0 < x + w + gap / 2. {
            chosen = i;
        }
        x += w + gap;
    }
    let grows: Vec<f32> = (0..tiles.len())
        .map(|i| ui.ease(id(("tira", i)), f32::from(u8::from(i == chosen)), 9.))
        .collect();
    let total: f32 = grows.iter().map(|g| 1. + 3.6 * g).sum();
    let mut x = area.x;
    for (i, (tile, g)) in tiles.iter().zip(&grows).enumerate() {
        let w = free * (1. + 3.6 * g) / total;
        let card = rect(x, area.y, w, area.h);
        x += w + gap;
        let name = id(("tapa", i, &tile.uri));
        ui.hit(name, card, Act::Open(tile.clone()));
        list_context(ui, card, tile);
        ui.clipped(card, 12., |ui| {
            let side = area.h.max(w);
            let art = rect(card.x + (w - side) / 2., card.y + (area.h - side) / 2., side, side);
            ui.picture(art, 0., &tile.cover, 1, mix(0.6, 1., *g), [0.; 4]);
            let a = ((g - 0.55) / 0.45).clamp(0., 1.);
            if a > 0. {
                ui.group(a, (0., 0.), 1., (0., 0.), |ui| {
                    ui.shade(rect(card.x, card.bottom() - 150., w, 150.), rgba(0x00000000), rgba(0x000000e0), false);
                    ui.write(card.x + 20., card.bottom() - 54., &tile.name, b(23.), rgb(0xffffff), w - 110.);
                    ui.write(card.x + 20., card.bottom() - 27., &tile.note, n(15.), rgb(0xe0e4e2), w - 110.);
                    go(ui, name ^ 4, card.right() - 42., card.bottom() - 44., 52., PLAY, Act::PlayTile(tile.uri.clone()));
                });
            } else if !now.is_empty() && now == tile.name {
                bars(ui, card.x + w / 2., card.bottom() - 26., 20., THEMES[0].g, app.now.playing);
            }
        });
    }
}

/// Clic derecho sobre una lista.
pub fn list_context(ui: &mut U, r: Rect, tile: &Tile) {
    if api::split(&tile.uri).is_some_and(|(kind, _)| matches!(kind, "playlist" | "album" | "artist")) {
        ui.context(r, Act::ListMenu(tile.clone()));
    }
}

/// Dibuja una lista en su lugar. Si se la borró, tiembla y se esfuma.
pub fn stay(ui: &mut U, key: u64, r: Rect, tile: &Tile, f: impl FnOnce(&mut U, Rect)) {
    let (r, seen) = ui.slot(key, r);
    let Some(since) = ui.leaving.iter().find(|l| l.0 == tile.uri).map(|l| l.1) else {
        if seen < 1. {
            return ui.group(seen, (0., 0.), 1., (0., 0.), |ui| f(ui, r));
        }
        return f(ui, r);
    };
    let shake = ui.since(since, 0., 0.6);
    let gone = ui.since(since, 0.45, 0.55);
    // Tiembla cada vez más fuerte hasta que empieza a deshacerse.
    let force = (shake * 5.).min(1.) * mix(2.5, 6., shake) * (1. - gone);
    let angle = shake * 58.;
    let shift = (angle.sin() * force, (angle * 1.7).cos() * force * 0.35 - 14. * gone * gone);
    ui.group((1. - gone) * (1. - gone * 0.3), shift, 1. - 0.12 * gone, r.center(), |ui| f(ui, r));
    // Mientras se va no se puede tocar.
    ui.hit(key ^ 0x60e, r, Act::Nothing);
    if gone <= 0. || gone >= 1. {
        return;
    }
    // El humo sale de toda la tarjeta y sube.
    let c = ui.theme.t2;
    let base = r.h.min(r.w).min(150.);
    for i in 0..18 {
        let spread = |k: f32| (i as f32 * k).fract();
        let late = spread(0.37) * 0.35;
        let t = ((gone - late) / (1. - late)).clamp(0., 1.);
        if t <= 0. {
            continue;
        }
        let size = base * mix(0.3, 0.8 + 0.3 * spread(0.71), t);
        let x = r.x + r.w * mix(0.08, 0.92, spread(0.618)) + (t * 5. + i as f32).sin() * 6.;
        let y = r.y + r.h * mix(0.2, 0.95, spread(0.445)) - base * 0.45 * t;
        ui.glow(rect(x - size / 2., y - size / 2., size, size), fade(c, 0.3 * (1. - t) * (t * 6.).min(1.)));
    }
}

pub fn wide_tile(ui: &mut U, r: Rect, tile: &Tile) {
    stay(ui, id(("lugar lista", &tile.uri)), r, tile, |ui, r| wide(ui, r, tile));
}

fn wide(ui: &mut U, r: Rect, tile: &Tile) {
    let th = ui.theme;
    let name = id(("lista", &tile.uri));
    let hot = ui.hit(name, r, Act::Open(tile.clone())) || ui.over(r);
    list_context(ui, r, tile);
    let on = ui.ease(name, f32::from(u8::from(hot)), 12.);
    ui.card(r, 12., th.sf);
    ui.clipped(r, 12., |ui| {
        ui.crop = 1. + 0.07 * on;
        ui.picture(rect(r.x, r.y, r.h, r.h), 0., &tile.cover, 1, mix(1., 0.7, on), [0.; 4]);
        ui.crop = 1.;
    });
    ui.fill(r, 12., fade(th.ov, on * 0.5));
    let lines = ui.wrap(&tile.name, m(16.), r.w - r.h - 30., 2);
    let mut y = r.y + r.h / 2. - 10. * lines.len() as f32;
    for l in &lines {
        ui.write(r.x + r.h + 16., y, l, m(16.), th.tx, r.w - r.h - 28.);
        y += 20.;
    }
    ui.write(r.x + r.h + 16., y + 3., &tile.note, n(14.), th.mu, r.w - r.h - 28.);
    if on > 0.02 {
        ui.group(on, (0., (1. - on) * 12.), 1., (0., 0.), |ui| {
            go(ui, name ^ 4, r.x + 52., r.y + 52., 44., PLAY, Act::PlayTile(tile.uri.clone()));
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Head {
    /// Portada, título y botones.
    Full,
    /// Sin encabezado: lo pone otro bloque.
    None,
}

/// Lo que va debajo del título de una página. En un álbum, los artistas llevan a la suya.
pub fn count_line(app: &App, ui: &mut U, x: f32, y: f32, st: Style, c: Color, room: f32) {
    let (text, note) = (count(app), &app.view.place.note);
    let album = matches!(&app.view.place.source, Some(Source::Item(uri)) if uri.starts_with("spotify:album:"));
    let known = |name: &str| app.view.tracks.iter().flat_map(|t| &t.crew).find(|a| a.1 == name).cloned();
    let crew: Option<Vec<_>> = if album && !note.is_empty() { note.split(", ").map(known).collect() } else { None };
    let (Some(crew), Some(rest)) = (crew, text.strip_prefix(note.as_str())) else {
        ui.write(x, y, &text, st, c, room);
        return;
    };
    let by = Track { crew, artists: note.clone(), cover: app.view.place.cover.clone(), ..Track::default() };
    let at = credits(ui, id("artista página"), x, y, &by, st, c, room, None) + st.size * 0.28;
    ui.write(x + at, y, rest.trim_start(), st, c, room - at);
}

/// "50 canciones", con lo que ya decía la nota adelante.
pub fn count(app: &App) -> String {
    let v = &app.view;
    let note = &v.place.note;
    let count = v.tracks.len();
    if v.place.source == Some(Source::News)
        && let Some((done, all)) = app.looking
    {
        return if all == 0 { tr("Buscando a quiénes sigues…").into() } else { tf!("Mirando artistas: {} de {}", done, all) };
    }
    if count == 0 || v.place.source == Some(Source::Profile) || is_artist(app) {
        return note.clone();
    }
    // Spotify dice cuántas son desde la primera página.
    let count = count.max(v.total);
    let songs = match (v.next.is_some() && v.total == 0, count) {
        (true, _) => tf!("más de {} canciones", count),
        (_, 1) => tr("1 canción").to_owned(),
        _ => tf!("{} canciones", count),
    };
    // Hasta que no llegan todas, la suma diría de menos.
    let long: u64 = v.tracks.iter().map(|t| t.ms).sum();
    let summed = v.next.is_none() && long > 0 && (v.whole() || v.place.source == Some(Source::Own));
    let songs = if summed { format!("{}, {}", songs, crate::hora::span(long)) } else { songs };
    if note.is_empty() { songs } else { format!("{} · {}", note, songs) }
}

pub fn is_artist(app: &App) -> bool {
    matches!(&app.view.place.source, Some(Source::Item(u)) if u.starts_with("spotify:artist:"))
}

/// Ícono de las páginas que no tienen portada propia, y el grosor de su línea.
pub fn emblem(app: &App) -> Option<(&'static str, f32)> {
    match app.view.place.source {
        Some(Source::Liked) => Some((HEART, 0.)),
        Some(Source::Stats(_)) => Some((CHART, 2.6)),
        Some(Source::News) => Some((SPARK, 1.6)),
        Some(Source::Own) => Some((NOTE, 1.4)),
        Some(Source::Profile) if app.view.place.cover.is_empty() => Some((crate::menu::PERSON, 1.4)),
        _ => None,
    }
}

/// Botón chico que queda marcado. Devuelve su ancho.
pub fn chip(ui: &mut U, x: f32, y: f32, text: &str, mark: Option<Color>, act: Act) -> f32 {
    let th = ui.theme;
    let w = ui.measure(text, m(15.)) + 32.;
    let r = rect(x, y, w, 38.);
    let key = id(("ficha", text));
    let hot = ui.hit(key, r, act);
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    if th.glass { ui.card(r, 19., th.s2) } else { ui.fill(r, 19., th.s2) }
    if let Some(c) = mark {
        ui.fill(r, 19., fade(c, 0.18));
        ui.stroke(r, 19., 1.5, c);
    }
    ui.fill(r, 19., fade(th.ov, on));
    ui.write(x + 16., y + 19., text, m(15.), mark.unwrap_or(th.tx), ANY);
    w
}

pub fn warning<A>(ui: &Ui<A>) -> Color {
    if ui.theme.light { rgb(0xa8321f) } else { rgb(0xff9b85) }
}

pub fn range_row(ui: &mut U, x: f32, y: f32, range: u8) -> f32 {
    let mut at = x;
    for (i, name) in [tr("Último mes"), tr("Seis meses"), tr("Un año"), tr("Historial")].into_iter().enumerate() {
        let mark = (usize::from(range) == i).then_some(ui.theme.g);
        at += chip(ui, at, y, name, mark, Act::Stats(i as u8)) + 8.;
    }
    y + 60.
}

/// Tiene sentido ofrecer Reproducir y Mezclar.
pub fn playable(app: &App) -> bool {
    let v = &app.view;
    let bare = app.shown_list().is_some() && v.next.is_none() && !v.loading && v.problem.is_empty();
    let empty = v.tracks.is_empty() && (bare || matches!(v.place.source, Some(Source::Stats(_) | Source::Own)));
    !empty && !(is_artist(app) && v.tracks.is_empty()) && !matches!(v.place.source, Some(Source::Profile | Source::News)) && !matches!(app.view.place.source, Some(Source::Search(_)))
}

/// Una lista, un álbum, un artista, Me gusta o los resultados de una búsqueda.
pub fn page(app: &App, ui: &mut U, x: f32, top: f32, w: f32, body: Rect, head: Head) -> f32 {
    let th = ui.theme;
    let v = &app.view;
    let place = &v.place;
    let mut y = top;
    let searching = matches!(place.source, Some(Source::Search(_)));
    let own = place.source == Some(Source::Profile);
    if head == Head::None {
    } else if searching {
        ui.write(x, y + 25., &place.title, Style { track: -0.035, ..b(34.) }, th.tx, w);
        y += 70.;
    } else {
        let size = 260f32.min(w * 0.36);
        let art = rect(x, y, size, size);
        let cover = if place.cover.is_empty() { v.tracks.first().map_or("", |t| t.cover.as_str()) } else { &place.cover };
        if let Some((icon, line)) = emblem(app) {
            if own {
                ui.fill(art, size / 2., th.g);
            } else {
                ui.shade(art, th.g, blend(th.g, th.bg, 0.65), false);
            }
            ui.icon(icon, art.center().0, art.center().1, size * 0.4, line, th.on);
        } else {
            ui.cover(art, if own || is_artist(app) { size / 2. } else { 12. }, cover, 1);
            cover_edit(app, ui, art, 12., art.bottom());
        }
        let left = x + size + 30.;
        let room = x + w - left;
        // El título más grande que entre en dos renglones.
        let mut title = Style { track: -0.038, ..b(58.) };
        let mut lines = ui.wrap(&place.title, title, room, 9);
        for smaller in [46., 36., 28.] {
            if lines.len() <= 2 && lines.iter().all(|l| ui.measure(l, title) <= room) {
                break;
            }
            title.size = smaller;
            lines = ui.wrap(&place.title, title, room, 9);
        }
        lines.truncate(3);
        let tall = title.size * 1.08;
        let above = art.bottom() - 54. - 22. - 20. - 14. - tall * lines.len() as f32;
        let widest = lines.iter().map(|l| ui.measure(l, title)).fold(0., f32::max);
        let last = lines.last().map_or(0., |l| ui.measure(l, title));
        let named = rect(left - 6., above, (widest + 60.).min(room + 6.), tall * lines.len() as f32);
        let mut at = art.bottom() - 54. - 22. - 20. - 14. - tall * lines.len() as f32;
        for l in &lines {
            ui.write(left - 2., at + tall / 2., l, title, th.tx, room);
            at += tall;
        }
        title_edit(app, ui, named, left + last + 30., at - tall / 2., 26.);
        count_line(app, ui, left, at + 22., n(16.), th.t2, room);
        if playable(app) {
            let first = pill(ui, left, art.bottom() - 54., 54., tr("Reproducir"), Some(PLAY), true, Act::PlayAll);
            let mut second = mix_button(ui, left + first + 10., art.bottom() - 54.);
            let kept = crate::menu::keep(app, ui, left + first + second + 20., art.bottom() - 54.);
            if kept > 0. {
                second += kept + 10.;
            }
            if let Some(Source::Item(uri)) = &place.source {
                button(ui, left + first + second + 47., art.bottom() - 27., 54., OUTSIDE, 20., 1.8, th.t2, None, Act::Web(api::web_link(uri)));
                crate::menu::dots(app, ui, left + first + second + 99., art.bottom() - 27.);
            }
        } else if own {
            edit_profile(app, ui, left, art.bottom() - 54.);
        } else {
            crate::menu::dots(app, ui, left + 14., art.bottom() - 27.);
        }
        y = art.bottom() + 32.;
    }

    if let Some(about) = &v.about {
        y = about_artist(app, ui, about, x, y, w);
    }
    match &place.source {
        Some(Source::Stats(range)) => y = range_row(ui, x, y, *range),
        Some(Source::Own) => y = crate::propias::row(app, ui, x, y, w),
        _ => {}
    }
    if own {
        let lists: Vec<&Tile> = app.library.lists.iter().filter(|l| app.own(l)).collect();
        y = group(app, ui, x, y, w, tr("Tus listas"), &lists);
        for (name, tiles) in &v.groups {
            y = group(app, ui, x, y, w, name, &tiles.iter().collect::<Vec<_>>());
        }
        if !v.tracks.is_empty() {
            heading(ui, x, y + 14., tr("Canciones que más escuchas"));
            y += 40.;
        }
    }
    if place.source == Some(Source::News) {
        for (name, tiles) in &v.groups {
            y = group(app, ui, x, y, w, name, &tiles.iter().collect::<Vec<_>>());
        }
    }
    if is_artist(app) && !v.tiles.is_empty() {
        heading(ui, x, y + 14., tr("Discografía"));
        y += 46.;
    }
    let titled = searching || matches!(place.source, Some(Source::Stats(_)));

    if !v.tiles.is_empty() {
        let cols = (w / 200.).floor().max(3.);
        y = grid(ui, "", x, y, w, &v.tiles.iter().collect::<Vec<_>>(), cols as usize);
        if titled && !v.tracks.is_empty() {
            heading(ui, x, y + 14., tr("Canciones"));
            y += 40.;
        }
    }
    // De un artista van antes que los discos.
    let songs = if is_artist(app) { &[][..] } else { &v.tracks[..] };
    let shown = app.sifted();
    if app.searchable() {
        y = filter_row(app, ui, x, y, w, shown.as_ref().filter(|_| !app.filter().is_empty()).map(|s| s.len()));
    }
    let columns = Room::of(w, songs.iter().any(|t| t.added > 0));
    let rows = shown.as_ref().map_or(songs.len(), |s| s.len());
    if rows > 0 {
        y = crate::columnas::names(app, ui, x, y, w, columns, songs.iter().any(|t| t.at > 0));
    }
    let start = y;
    let first = ((body.y - start) / 64.).max(0.) as usize;
    for nth in first..rows {
        // `i` es el lugar en la lista entera, aunque se vean solo algunas.
        let i = shown.as_ref().map_or(nth, |s| s[nth]);
        let t = &songs[i];
        let r = rect(x, start + nth as f32 * 64., w, 64.);
        if r.y > body.bottom() {
            break;
        }
        // Las primeras entran de a una.
        let late = ui.since(v.since, (nth as f32).min(9.) * 0.035, 0.45);
        let k = curve(OUT, late);
        ui.group(k, (0., (1. - k) * 22.), 1., (0., 0.), |ui| {
            // Al cambiar el orden, cada una se corre a su lugar nuevo.
            let (place, seen) = ui.slot(id(("lugar canción", &t.uri, t.mark, v.place.title.as_str())), r);
            ui.group(seen, (0., 0.), 1., (0., 0.), |ui| song(app, ui, place, List::View, i, t, columns));
            crate::arrastre::row(app, ui, r, i);
        });
    }
    y += rows as f32 * 64.;
    // Un límite a mitad de camino no borra lo que ya se encontró, pero se dice.
    if place.source == Some(Source::News) && !v.groups.is_empty() && app.looking.is_none() {
        let text = match app.unseen {
            _ if !v.problem.is_empty() => v.problem.clone(),
            0 => String::new(),
            n => tf!("Faltan {} artistas por mirar. Fluify va de a 30, para no gastar los pedidos que da Spotify: sigue la próxima vez que entres.", n),
        };
        for l in ui.wrap(&text, n(15.), w, 4) {
            ui.write(x, y + 14., &l, n(15.), th.mu, w);
            y += 24.;
        }
    }
    let empty = v.tracks.is_empty() && v.tiles.is_empty() && v.groups.is_empty();
    let looking = place.source == Some(Source::News) && app.looking.is_some();
    if v.loading || (empty && v.next.is_some()) || looking {
        spinner(ui, x + w / 2., y + 40.);
        y += 80.;
    } else if v.partial {
        y += 20.;
        let text = if place.source == Some(Source::News) {
            tr("Para mostrar las novedades de los artistas que sigues, Spotify pide un permiso que Fluify antes no usaba.")
        } else {
            tr("Para mostrar lo que más escuchas y los artistas que sigues, Spotify pide un permiso que Fluify antes no usaba.")
        };
        for l in ui.wrap(text, n(16.), w, 4) {
            ui.write(x, y + 14., &l, n(16.), th.mu, w);
            y += 26.;
        }
        y = permit(app, ui, x, y);
    } else if empty && v.about.as_ref().is_none_or(|a| a.limit.is_empty()) {
        let text = if !v.problem.is_empty() {
            v.problem.as_str()
        } else if searching {
            tr("No encontré nada con ese nombre.")
        } else if place.source == Some(Source::Liked) {
            tr("Todavía no marcaste ninguna canción. Toca el corazón de una y aparece aquí.")
        } else if place.source == Some(Source::Own) {
            tr("Agrega canciones que tengas en esta PC, en MP3, M4A, FLAC, WAV u OGG. Suenan aparte de las de Spotify, y los archivos quedan donde están.")
        } else if place.source == Some(Source::News) {
            tr("No salió nada en los últimos dos meses, o todavía no sigues a ningún artista en Spotify.")
        } else if app.shown_list().is_some() {
            tr("Esta lista está vacía. Haz clic derecho en cualquier canción y elige Agregar a una lista.")
        } else {
            tr("Aquí todavía no hay nada.")
        };
        for l in ui.wrap(text, n(16.), w, 4) {
            ui.write(x, y + 14., &l, n(16.), th.mu, w);
            y += 26.;
        }
        if matches!(place.source, Some(Source::Stats(_))) && !v.problem.is_empty() {
            y = permit(app, ui, x, y);
        }
    }
    y
}

/// Buscador de la lista que se está viendo, y cuántas encontró.
fn filter_row(app: &App, ui: &mut U, x: f32, y: f32, w: f32, found: Option<usize>) -> f32 {
    let th = ui.theme;
    let r = rect(x, y, 330f32.min(w), 42.);
    let here = app.focus == Some(Field::Filter);
    let on = ui.ease(id("buscar en la lista"), f32::from(u8::from(here)), 16.);
    if th.glass { ui.card(r, 21., th.s2) } else { ui.fill(r, 21., th.s2) }
    ui.stroke(r, 21., 1.5, fade(th.g, on));
    ui.icon(LENS, r.x + 24., r.center().1, 17., 1.8, th.t2);
    let written = !app.inputs[&Field::Filter].text.is_empty();
    field(app, ui, Field::Filter, rect(r.x + 44., r.y, r.w - if written { 86. } else { 114. }, r.h), n(15.), tr("Buscar en esta lista"));
    if written {
        button(ui, r.right() - 22., r.center().1, 32., CLOSE, 13., 1.9, th.t2, None, Act::ClearFilter);
    } else {
        key_hint(ui, r.right() - 10., r.center().1, "Ctrl F");
    }
    if let Some(found) = found {
        let text = match found {
            0 => tr("Ninguna coincide").to_owned(),
            1 => tr("Una canción").to_owned(),
            n => tf!("{} canciones", n),
        };
        ui.write(r.right() + 16., r.center().1, &text, n(15.), th.mu, x + w - r.right() - 16.);
    }
    y + 58.
}

/// Conviene pedir otra página. De un artista solo si se bajó: cada pedido cuenta.
pub fn more_wanted(app: &App, ui: &U, key: u64) -> bool {
    ui.near_end(key)
        && (!is_artist(app) || match ui.went_down(key) {
            Some(by) => by > 0.,
            // Recién abierta todavía no se midió.
            None => app.view.since.elapsed().as_secs() >= 2,
        })
}

/// Dónde se desplaza lo del medio, según la distribución.
pub fn main_scroll(app: &App) -> u64 {
    let page = id((app.view.place.title.as_str(), app.history.len()));
    page ^ match app.account.layout {
        1 => crate::bloques::BODY,
        2 => crate::escenario::BODY,
        _ => CENTER,
    }
}

/// Botón redondo para mezclar, al lado del de reproducir. Devuelve su ancho.
pub fn mix_button(ui: &mut U, x: f32, y: f32) -> f32 {
    let th = ui.theme;
    button(ui, x + 27., y + 27., 54., MIX, 24., 2., th.tx, Some(th.s2), Act::Mix);
    54.
}

/// La biografía, corta o entera. Devuelve hasta dónde llega.
fn biography(app: &App, ui: &mut U, x: f32, top: f32, w: f32) -> f32 {
    let th = ui.theme;
    let Some(Source::Item(uri)) = &app.view.place.source else { return top };
    let Some(life) = app.lives.get(uri) else { return top };
    let st = n(15.);
    let room = w - 48.;
    let mut lines: Vec<(f32, String)> = Vec::new();
    let mut longer = false;
    let mut tall = 0.;
    match life {
        None => lines.push((0., tr("Buscando su biografía…").into())),
        Some(None) => lines.push((0., tr("Wikipedia no tiene una biografía de este artista.").into())),
        Some(Some(life)) if app.life_open => {
            longer = true;
            for part in life.text.lines() {
                for l in ui.wrap(part, st, room, usize::MAX) {
                    lines.push((tall, l));
                    tall += 23.;
                }
                tall += 10.;
            }
            tall -= 33.;
        }
        Some(Some(life)) => {
            // Alcanza con mirar el comienzo: lo demás no entra en cuatro renglones.
            let start: String = life.text.chars().take(1500).collect();
            let all = ui.wrap(&start, st, room, 5);
            longer = all.len() > 4;
            for (i, l) in all.into_iter().take(4).enumerate() {
                tall = i as f32 * 23.;
                lines.push((tall, if longer && i == 3 { format!("{l}…") } else { l }));
            }
        }
    }
    let found = matches!(life, Some(Some(_)));
    let h = tall + if found { 122. } else { 86. };
    let r = rect(x, top, w, h);
    ui.card(r, 14., if th.glass { th.sf } else { th.s2 });
    ui.write(x + 24., top + 28., tr("Biografía"), b(17.), th.tx, ANY);
    for (at, l) in &lines {
        let y = top + 58. + at;
        if ui.visible(rect(x, y - 12., w, 24.)) {
            ui.write(x + 24., y, l, st, if found { th.t2 } else { th.mu }, room + 12.);
        }
    }
    if let Some(Some(life)) = life {
        let y = r.bottom() - 26.;
        if longer {
            let text = if app.life_open { tr("Leer menos") } else { tr("Leer más") };
            let wide = ui.measure(text, m(15.));
            let hot = ui.hit(id("leer más"), rect(x + 14., y - 16., wide + 20., 32.), Act::Life);
            ui.write(x + 24., y, text, m(15.), if hot { th.tx } else { th.g }, ANY);
        }
        // La licencia de Wikipedia pide nombrarla y enlazar el artículo.
        let credit = "Wikipedia · CC BY-SA 4.0";
        let wide = ui.measure(credit, n(13.));
        let hot = ui.hit(id("fuente"), rect(r.right() - 34. - wide, y - 16., wide + 20., 32.), Act::Web(life.page.clone()));
        ui.label(r.right() - 24., y, credit, n(13.), if hot { th.tx } else { th.mu }, ANY, Align::Right);
    }
    r.bottom()
}

/// Los datos de un artista y sus canciones. Devuelve hasta dónde llega.
fn about_artist(app: &App, ui: &mut U, about: &api::About, x: f32, top: f32, w: f32) -> f32 {
    let th = ui.theme;
    let mut facts: Vec<(String, &str)> = Vec::new();
    for (n, one, many) in [(about.albums, tr("álbum"), tr("álbumes")), (about.singles, tr("sencillo o EP"), tr("sencillos y EP"))] {
        if n > 0 {
            facts.push((n.to_string(), if n == 1 { one } else { many }));
        }
    }
    if !about.first.is_empty() {
        facts.push((about.first.clone(), tr("primer álbum")));
    }
    let mut top = top;
    if !about.limit.is_empty() {
        for l in ui.wrap(&about.limit, n(15.), w, 3) {
            ui.write(x, top + 10., &l, n(15.), th.mu, w);
            top += 23.;
        }
        top += 14.;
    }
    // Sin nada para contar, la tarjeta no va.
    let blank = facts.is_empty() && about.last.is_none();
    let r = rect(x, top, w, if blank { 0. } else { 104. });
    if !blank {
        ui.card(r, 14., if th.glass { th.sf } else { th.s2 });
    }
    let mut at = r.x + 24.;
    for (value, name) in &facts {
        let wide = ui.write(at, r.y + 41., value, b(26.), th.tx, ANY).max(ui.write(at, r.y + 69., name, n(14.), th.mu, ANY));
        at += wide + 34.;
    }
    let right = r.right() - 10.;
    if let Some((tile, date)) = about.last.as_ref().filter(|_| right - at > 190.) {
        let spot = rect(at - 10., r.y + 12., right - at - 4., 80.);
        let key = id("lo último");
        let hot = ui.hit(key, spot, Act::Open(tile.clone()));
        list_context(ui, spot, tile);
        let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
        ui.fill(spot, 12., fade(th.ov, on));
        ui.cover(rect(spot.x + 10., spot.y + 10., 60., 60.), 6., &tile.cover, 0);
        let room = spot.w - 94.;
        ui.write(spot.x + 84., spot.y + 19., tr("Lo último"), n(13.), th.mu, room);
        ui.write(spot.x + 84., spot.y + 41., &tile.name, m(15.), th.tx, room);
        ui.write(spot.x + 84., spot.y + 62., &hora::long(date), n(13.), th.mu, room);
    }
    let mut y = biography(app, ui, x, r.bottom() + if blank { 0. } else { 14. }, w) + 28.;
    if !app.view.tracks.is_empty() {
        heading(ui, x, y + 14., tr("Canciones"));
        y += 40.;
        for (i, t) in app.view.tracks.iter().enumerate() {
            let row = rect(x, y, w, 64.);
            if ui.visible(row) {
                song(app, ui, row, List::View, i, t, Room::of(w, false));
            }
            y += 64.;
        }
        if app.view.digging {
            spinner(ui, x + 40., y + 30.);
            y += 60.;
        } else if app.more_songs() {
            pill(ui, x, y + 10., 42., tr("Más canciones"), None, false, Act::MoreSongs);
            y += 60.;
        }
        y += 24.;
    }
    y
}

fn permit(app: &App, ui: &mut U, x: f32, y: f32) -> f32 {
    let text = if app.logging_in { tr("Sigue en el navegador…") } else { tr("Dar permiso") };
    pill(ui, x, y + 14., 48., text, None, true, if app.logging_in { Act::Nothing } else { Act::LogIn });
    y + 80.
}

/// `group` distingue al mismo artista en dos partes de una página: se mueve solo el que se toca.
fn square_tile(ui: &mut U, group: &str, r: Rect, tile: &Tile) {
    stay(ui, id(("lugar cuadro", group, &tile.uri)), r, tile, |ui, r| square(ui, group, r, tile));
}

fn square(ui: &mut U, group: &str, r: Rect, tile: &Tile) {
    let th = ui.theme;
    let name = id(("cuadro", group, &tile.uri));
    let hot = ui.hit(name, r, Act::Open(tile.clone())) || ui.over(r);
    list_context(ui, r, tile);
    let on = ui.ease(name, f32::from(u8::from(hot)), 12.);
    let round = tile.uri.starts_with("spotify:artist:");
    let art = rect(r.x, r.y - 4. * on, r.w, r.w);
    ui.cover(art, if round { r.w / 2. } else { 12. }, &tile.cover, 1);
    let (x, align) = if round { (r.center().0, Align::Center) } else { (r.x, Align::Left) };
    ui.label(x, r.y + r.w + 20., &tile.name, m(15.), th.tx, r.w, align);
    ui.label(x, r.y + r.w + 41., &tile.note, n(14.), th.mu, r.w, align);
    if on > 0.02 && !round {
        ui.group(on, (0., (1. - on) * 12.), 1., (0., 0.), |ui| {
            go(ui, name ^ 4, art.right() - 34., art.bottom() - 34., 46., PLAY, Act::PlayTile(tile.uri.clone()));
        });
    }
}

pub fn spinner(ui: &mut U, x: f32, y: f32) {
    let time = ui.time;
    for i in 0..3 {
        let up = ((time * 5. - i as f32 * 0.7).sin() * 0.5 + 0.5) * 8.;
        ui.fill(rect(x - 17. + i as f32 * 13., y - up, 8., 8.), 4., fade(ui.theme.g, 0.5 + up / 16.));
    }
    ui.moving = true;
}

/// Panel derecho: lo que suena, los controles y lo que sigue.
pub fn aside(app: &App, ui: &mut U, area: Rect) {
    let th = ui.theme;
    if th.glass {
        ui.card(area, 0., th.sf);
    } else {
        ui.line(rect(area.x - 1., 0., 1., area.h), th.ln);
    }
    // En una ventana baja la portada se achica, para que la cola tenga lugar.
    let side = area.w.min(ui.h * 0.46);
    let art = rect(area.x, 0., area.w, side);
    let Some(item) = app.now.item.clone() else {
        ui.icon(NOTE, area.center().0, side / 2., 90., 1.2, fade(th.mu, 0.5));
        ui.label(area.center().0, side - 40., tr("Elige algo para escuchar"), m(17.), th.t2, area.w - 40., Align::Center);
        if app.now.phase != Phase::Ready {
            let text = match app.now.phase {
                Phase::Starting => tr("Abriendo el reproductor…"),
                Phase::Pairing => tr("Falta vincular el reproductor"),
                _ => tr("Falta configurar el reproductor"),
            };
            ui.label(area.center().0, side - 10., text, n(14.), th.mu, area.w - 40., Align::Center);
            if app.now.phase != Phase::Starting {
                let w = ui.measure(tr("Configurarlo"), m(16.)) + 48.;
                pill(ui, area.center().0 - w / 2., side + 18., 48., tr("Configurarlo"), None, true, Act::SetUp);
            }
        }
        return;
    };
    let hot = ui.hit(id("portada"), art, Act::Grow) || ui.over(art);
    ui.grip(id("portada"), Act::Drag(List::Now, 0));
    // La tapa se vuelve transparente hacia abajo: sirve para cualquier fondo.
    playing_cover(app, ui, art, 0., 2, [1., side, side * 0.54, 0.]);
    // Para que se lean los botones de la ventana, que van encima.
    ui.shade(rect(area.x, 0., area.w, 72.), rgba(0x00000090), rgba(0x00000000), false);
    let on = ui.ease(id("portada"), if hot { 1. } else { 0.75 }, 12.);
    ui.group(on, (0., 0.), 1., (0., 0.), |ui| {
        button(ui, area.right() - 40., 56., 44., GROW, 19., 1.8, rgb(0xffffff), None, Act::Grow);
        ui.fill(rect(area.right() - 62., 34., 44., 44.), 22., rgba(0x000000a0));
        ui.icon(GROW, area.right() - 40., 56., 19., 1.8, rgb(0xffffff));
    });
    let (x, w) = (area.x + 26., area.w - 52.);
    let y = side - 62.;
    let track = as_track(&item);
    let st = Style { track: -0.028, ..b(28.) };
    // Acá no se ve el nombre del álbum: se llega por el de la canción.
    if track.album_uri.is_empty() {
        ui.write(x, y + 18., &item.name, st, th.tx, w - 100.);
    } else {
        link(ui, id("título panel"), x, y + 18., &item.name, st, th.tx, w - 100., Act::Open(album_tile(&track)), None);
    }
    credits(ui, id("artista panel"), x, y + 48., &track, n(16.), th.t2, w - 100., None);
    heart(app, ui, x + w - 23., y + 36., 46., 22., &item.uri, th.t2);
    progress(app, ui, rect(x, y + 72., w, 20.));
    ui.write(x, y + 103., &clock(app.now.position_ms()), n(14.), th.mu, ANY);
    total(app, ui, x + w, y + 103., item.ms, n(14.), th.mu, Align::Right);
    crate::dispositivos::label(app, ui, area.center().0, y + 103., w - 110.);
    transport(app, ui, area.center().0, y + 164., 64., 12.);
    let wide = ui.write(x, y + 228., tr("Fila de reproducción"), m(15.), th.tx, ANY);
    crate::fila::opener(app, ui, x + wide + 24., y + 228., 36.);
    volume(app, ui, x + w, y + 228., 84.);
    let top = y + 249.;
    if area.h > top + 40. {
        queue(app, ui, rect(area.x + 20., top, area.w - 40., area.h - top), 60, QUEUE);
    }
}

/// Biblioteca a la izquierda: angosta, y se abre al acercar el mouse.
/// Cómo se comporta la barra: sale del ícono que está al lado del logo.
fn rail_menu(app: &App, ui: &mut U) {
    let Some(since) = app.rail_menu.filter(|_| app.account.layout == 0) else { return };
    let th = ui.theme;
    ui.hit(id("fuera"), rect(0., 0., ui.w, ui.h), Act::RailMenu);
    let t = curve(OUT, ui.since(since, 0., 0.2));
    let from = if ui.peek(id("riel")) > 0.3 { RAIL_OPEN - 58. } else { 30. };
    let r = rect(from, 74., 290., 3. * 58. + 16.);
    ui.group(t, (0., (1. - t) * -10.), mix(0.96, 1., t), (r.x, r.y), |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        let kinds = [
            (tr("Auto"), tr("Se abre al acercar el mouse.")),
            (tr("Abierta"), tr("Queda siempre a la vista.")),
            (tr("Angosta"), tr("Solo los íconos.")),
        ];
        for (i, (name, note)) in kinds.into_iter().enumerate() {
            let row = rect(r.x + 8., r.y + 8. + i as f32 * 58., r.w - 16., 58.);
            let here = usize::from(app.account.rail) == i;
            let key = id(("barra lateral", i));
            let hot = ui.hit(key, row, Act::Rail(i as u8));
            let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
            ui.fill(row, 10., fade(th.ov, on));
            ui.write(row.x + 14., row.y + 20., name, m(15.), if here { th.g } else { th.tx }, row.w - 60.);
            ui.write(row.x + 14., row.y + 40., note, n(13.), th.mu, row.w - 60.);
            if here {
                ui.icon(CHECK, row.right() - 24., row.center().1, 17., 2.4, th.g);
            }
        }
    });
}

pub fn rail(app: &mut App, ui: &mut U) {
    let th = ui.theme;
    let held = id("riel");
    let wide = ui.peek(held);
    let fixed = rail_fixed(app, ui);
    let free = app.big.is_none() && app.finder.is_none() && app.step == 0 && app.menu.is_none() && app.list_menu.is_none() && ui.roam.is_none();
    let over = ui.inside && ui.slide.is_none() && ui.mouse.0 < mix(RAIL, RAIL_OPEN, wide) && ui.within(rect(0., 0., RAIL_OPEN, ui.h)) && free;
    // Mientras se cambia una lista de lugar queda abierta.
    let sorting = app.drag.as_ref().is_some_and(|d| d.sort) && ui.mouse.0 < RAIL_OPEN + 40. && wide > 0.3;
    let open = fixed || sorting || (over || (app.rail_menu.is_some() || app.order_menu.is_some()) && wide > 0.3) && app.account.rail != 2;
    let t = ui.ease(held, f32::from(u8::from(open)), 11.);
    let area = rect(0., 0., mix(RAIL, RAIL_OPEN, t), ui.h);
    if t > 0.01 {
        if th.glass {
            // El vidrio se va de a poco, cuando ya no quedan palabras: si no, al final cambia de golpe.
            let k = (t / 0.45).min(1.);
            ui.group(k * k * (3. - 2. * k), (0., 0.), 1., (0., 0.), |ui| ui.glass_only(area, th.rail));
        } else {
            if !fixed {
                ui.shadow(area, 0., 30., 0., fade(th.sh, 0.7 * t));
            }
            ui.fill(area, 0., blend(th.bg, th.rail, t));
        }
    }
    ui.block(area);
    ui.line(rect(area.w, 0., 1., area.h), th.ln);
    let words = ((t - 0.35) / 0.65).clamp(0., 1.);
    let slip = (1. - words) * -10.;
    let mut more = false;
    ui.clipped(area, 0., |ui| {
        // El ícono de la barra ofrece cómo dejarla. Angosta no entra: aparece al señalar el logo.
        if words <= 0. {
            let r = rect(22., 24., 44., 44.);
            let hot = ui.hit(id("abrir riel"), r, Act::RailMenu);
            ui.named(id("abrir riel"));
            let on = ui.ease(id("abrir riel"), f32::from(u8::from(hot)), 16.);
            ui.fill(r, 12., fade(th.ov, on));
            ui.group(1. - on, (0., 0.), 1., (0., 0.), |ui| ui.logo(44., 46., 34.));
            ui.group(on, (0., 0.), 1., (0., 0.), |ui| ui.icon(PANEL, 44., 46., 22., 1.8, th.tx));
        } else {
            ui.logo(44., 46., 34.);
        }
        ui.group(words, (slip, 0.), 1., (0., 0.), |ui| {
            ui.write(74., 46., "Fluify", b(20.), th.tx, ANY);
            if words > 0. {
                button(ui, RAIL_OPEN - 38., 46., 40., PANEL, 20., 1.8, if fixed { th.g } else { th.mu }, None, Act::RailMenu);
            }
        });
        let source = &app.view.place.source;
        let nav = [(tr("Inicio"), HOME, Act::Home, source.is_none()), (tr("Me gusta"), HEART, Act::Likes, *source == Some(Source::Liked)),
            (tr("Estadísticas"), CHART, Act::Stats(0), matches!(source, Some(Source::Stats(_)))),
            (tr("Novedades"), SPARK, Act::News, *source == Some(Source::News)),
            (tr("Tu música"), NOTE, Act::Own, *source == Some(Source::Own)),
        ];
        for (i, (name, icon, act, here)) in nav.into_iter().enumerate() {
            let r = rect(16., 84. + i as f32 * 50., area.w - 32., 50.);
            let key = id(("nav", i));
            let hot = ui.hit(key, r, act);
            if words <= 0. {
                ui.named(key);
            }
            let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
            ui.fill(r, 12., fade(th.ov, on));
            let c = blend(th.mu, th.tx, if here { 1. } else { on });
            ui.icon(icon, 44., r.y + 25., 22., if here && i < 2 { 0. } else { 1.8 }, if here { th.g } else { c });
            ui.group(words, (slip, 0.), 1., (0., 0.), |ui| {
                ui.write(77., r.y + 25., name, m(15.), c, ANY);
            });
        }
        ui.line(rect(16., 344., area.w - 32., 1.), th.ln);
        let r = rect(16., 350., area.w - 32., 50.);
        let hot = ui.hit(id("lista nueva"), r, Act::Ask(Ask::New(Vec::new())));
        if words <= 0. {
            ui.named(id("lista nueva"));
        }
        let on = ui.ease(id("lista nueva"), f32::from(u8::from(hot)), 16.);
        ui.fill(r, 12., fade(th.ov, on));
        let c = blend(th.mu, th.tx, on);
        ui.icon(crate::menu::PLUS, 44., 375., 22., 1.8, c);
        ui.group(words, (slip, 0.), 1., (0., 0.), |ui| {
            ui.write(77., 375., tr("Nueva lista"), m(15.), c, ANY);
            if words > 0. {
                crate::orden::button_at(app, ui, RAIL_OPEN - 38., 375.);
            }
        });
        let body = rect(0., 405., area.w, area.h - 405.);
        let playing = app.now.item.as_ref().map(|i| i.album.clone()).unwrap_or_default();
        let here = match source {
            Some(Source::Item(uri)) => uri.clone(),
            _ => String::new(),
        };
        ui.scroll(SHELF, body, |ui, at| {
            let all = app.library.lists.iter().chain(&app.library.albums);
            let first = (at / 62.) as usize;
            for (i, tile) in all.enumerate().skip(first) {
                let r = rect(16., body.y + i as f32 * 62. - at, area.w - 32., 62.);
                if r.y > body.bottom() {
                    break;
                }
                let list = i < app.library.lists.len();
                stay(ui, id(("lugar estante", &tile.uri)), r, tile, |ui, r| {
                    let key = id(("estante", &tile.uri));
                    if list {
                        ui.grip(key, Act::ListLift(tile.clone()));
                    }
                    let hot = ui.hit(key, r, Act::Open(tile.clone()));
                    if words <= 0. {
                        ui.named(key);
                    }
                    list_context(ui, r, tile);
                    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
                    ui.fill(r, 12., fade(th.ov, if here == tile.uri { 1. } else { on }));
                    let now = !playing.is_empty() && tile.name == playing && tile.uri.starts_with("spotify:album:");
                    let art = rect(21., r.y + 8., 46., 46.);
                    ui.picture(art, 8., &tile.cover, 0, if now { 0.4 } else { 1. }, [0.; 4]);
                    if now {
                        bars(ui, 44., r.y + 31., 18., THEMES[0].g, app.now.playing);
                    }
                    ui.group(words, (slip, 0.), 1., (0., 0.), |ui| {
                        let pin = list && app.pinned(&tile.uri);
                        let room = RAIL_OPEN - 81. - if pin { 48. } else { 26. };
                        if pin {
                            ui.icon(crate::orden::PIN, RAIL_OPEN - 34., r.y + 31., 17., 1.7, th.g);
                        }
                        ui.write(81., r.y + 21., &tile.name, m(15.), if now { th.g } else { th.tx }, room);
                        ui.write(81., r.y + 42., &tile.note, n(14.), th.mu, room);
                    });
                });
                if list {
                    crate::orden::spot(app, ui, r, i, false);
                }
            }
            (app.library.lists.len() + app.library.albums.len()) as f32 * 62. + 16.
        });
        more = ui.near_end(SHELF);
    });
    if more && app.library.ready {
        app.more_library();
    }
}

// ---------- Portada grande ----------

pub fn big(app: &mut App, ui: &mut U) {
    let th = ui.theme;
    let Some(big) = &app.big else { return };
    let item = app.now.item.clone().unwrap_or_default();
    let (since, from) = (big.since, big.from);
    let closing = big.closing.map(|c| ui.since(c, 0., CLOSING.as_secs_f32()));
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);

    // Medidas pensadas para 1440×900, achicadas si la ventana es menor.
    let side = 560f32.min(ui.h - 340.).min(ui.w * 0.42).max(220.);
    let left = 110f32.min(ui.w * 0.076);
    let art = rect(left, 100f32.min((ui.h - side - 200.).max(60.) / 1.4).max(60.), side, side);

    let wash = match closing {
        Some(t) => 1. - ((t - 0.44) / 0.56).clamp(0., 1.),
        None => ui.since(since, 0., 0.45),
    };
    ui.fill(all, 0., fade(th.bg, wash));
    if th.glass {
        ui.group(wash, (0., 0.), 1., (0., 0.), |ui| ui.wall());
    }
    if let (Some((_, _, born, tint)), false) = (ui.covers.wall.clone(), th.glass) {
        // Un resplandor del color de la tapa, que respira mientras suena.
        let grow = ui.since(born, 0., 1.);
        let c = hsl(tint.hue, (tint.saturation * 1.1).min(0.8), if th.light { 0.62 } else { 0.42 });
        let breath = if app.now.playing { (ui.time * 1.05).sin() * 0.5 + 0.5 } else { 0.5 };
        ui.idle |= app.now.playing;
        let r = rect(art.center().0 - 640., art.center().1 - 640., 1280., 1280.).scaled(0.92 + 0.16 * breath);
        ui.glow(r, fade(c, wash * grow * (0.6 + 0.25 * breath)));
    }

    if app.now.playing && !app.account.waves_off {
        skyline(app, ui, wash);
    }
    apertura(app, ui, art, &item, since, from, closing);

    // Lo demás entra cuando la portada ya se abrió.
    let show = match closing {
        Some(t) => 1. - (t / 0.4).min(1.),
        None => ui.since(since, 0.55, 0.6),
    };
    if show <= 0. {
        return;
    }
    ui.group(show, (0., 0.), 1., (0., 0.), |ui| {
        button(ui, ui.w - 68., 54., 48., DOWN, 22., 1.8, th.tx, Some(th.s2), Act::Shrink);
        if !is_own(&item.uri) {
            button(ui, ui.w - 128., 54., 48., OUTSIDE, 20., 1.8, th.t2, None, Act::Web(api::web_link(&item.uri)));
        }
        let x = art.right() + 80.;
        let w = ui.w - x - 64.;
        let mut size = Style { track: -0.037, ..b(62.) };
        let mut lines = ui.wrap(&item.name, size, w - 90., 9);
        for smaller in [50., 40., 32., 26.] {
            if lines.len() <= 2 && lines.iter().all(|l| ui.measure(l, size) <= w - 60.) {
                break;
            }
            size.size = smaller;
            lines = ui.wrap(&item.name, size, w - 60., 9);
        }
        lines.truncate(3);
        let tall = size.size * 1.12;
        // El nombre sube palabra por palabra, al abrir y al cambiar de canción.
        let start = app.swap.as_ref().map_or(since, |s| s.since.max(since));
        let mut y = art.y + 34.;
        let mut nth = 0;
        for l in &lines {
            let mut at = x;
            ui.clipped(rect(x - 6., y - tall * 0.12, w + 20., tall * 1.2), 0., |ui| {
                for word in l.split(' ') {
                    let k = curve(OUT, ui.since(start, 0.25 + nth as f32 * 0.07, 0.7));
                    nth += 1;
                    let wide = ui.measure(word, size);
                    ui.group(1., (0., (1. - k) * tall * 1.3), 1., (0., 0.), |ui| {
                        ui.write(at, y + tall / 2., word, size, th.tx, x + w - at);
                    });
                    at += wide + size.size * 0.26;
                }
            });
            y += tall;
        }
        who(app, ui, &item, x, y + 26., n(19.), th.t2, w);
        y += 76.;
        let bottom = ui.h - 150.;
        let words = app.account.words && !app.account.words_off;
        if bottom > y + 90. {
            if app.account.words_off {
                ui.write(x, y + 10., tr("Fila de reproducción"), m(15.), th.tx, ANY);
            } else {
                let mut at = x - 14.;
                for (name, here, act) in [(tr("Fila de reproducción"), !words, Act::Words(false)), (tr("Letra"), words, Act::Words(true))] {
                    let r = rect(at, y - 7., ui.measure(name, m(15.)) + 28., 34.);
                    let key = id(("parte", name));
                    let hot = ui.hit(key, r, act);
                    let on = ui.ease(key, if here { 1. } else if hot { 0.5 } else { 0. }, 14.);
                    ui.fill(r, 17., fade(th.ov, on));
                    ui.write(at + 14., y + 10., name, m(15.), blend(th.mu, th.tx, on), ANY);
                    at += r.w + 4.;
                }
            }
        }
        if words && bottom > y + 90. {
            crate::letras::draw(app, ui, rect(x, y + 42., w, bottom - y - 42.));
        } else if bottom > y + 90. {
            let room = ((bottom - y - 30.) / 58.).floor().max(1.);
            queue(app, ui, rect(x - 6., y + 30., w, room * 58.), 5.min(room as usize), QUEUE ^ 0x10);
        }

        let lift = curve(OUT, ui.since(since, 0.7, 0.6));
        let low = ui.h - 34.;
        ui.group(lift, (0., (1. - lift) * 22.), 1., (0., 0.), |ui| {
            let (l, r) = (art.x, ui.w - 64.);
            progress(app, ui, rect(l, low - 102., r - l, 20.));
            let y = low - 36.;
            let time = format!("{} / ", clock(app.now.position_ms()));
            let wide = ui.write(l, y, &time, n(15.), th.t2, ANY);
            total(app, ui, l + wide + 9., y, item.ms, n(15.), th.t2, Align::Left);
            transport(app, ui, (l + r) / 2., y, 72., 12.);
            volume(app, ui, r, y, 120.);
            heart(app, ui, r - 190., y, 46., 22., &item.uri, th.t2);
            crate::dispositivos::places(app, ui, r - 236., y, 46.);
        });
    });
}

/// La portada aparece como una línea que vuela desde el clic y se abre hacia arriba y abajo.
pub fn apertura(app: &App, ui: &mut U, art: Rect, item: &Item, since: std::time::Instant, from: (f32, f32), closing: Option<f32>) {
    let center = art.center();
    // `line`: ancho de la línea. `open`: cuánto se abrió. `fly`: cuánto falta para llegar.
    let (line, open, fly) = match closing {
        Some(t) => {
            let c = [0.5, 0., 0.2, 1.];
            let shut = curve(c, (t / 0.6).min(1.));
            (1. - curve(c, ((t - 0.6) / 0.4).clamp(0., 1.)), 1. - shut, 0.)
        }
        None => {
            let t = ui.since(since, 0., 1.15);
            let come = curve(OPEN, (t / 0.45).min(1.));
            (come, curve(OPEN, ((t - 0.45) / 0.55).clamp(0., 1.)), 1. - come)
        }
    };
    if open >= 1. && fly <= 0. {
        ui.shadow(art, 10., 50., 24., fade(ui.theme.sh, 0.5));
        ui.hit(id("portada grande"), art, Act::Nothing);
        ui.grip(id("portada grande"), Act::Drag(List::Now, 0));
        playing_cover(app, ui, art, 10., 2, [0.; 4]);
        return;
    }
    let thin = (3. / art.h).max(0.006);
    let (w, h) = (art.w * line, art.h * mix(thin, 1., open));
    let at = ((from.0 - center.0) * fly, (from.1 - center.1) * fly);
    let slit = rect(center.0 - w / 2. + at.0, center.1 - h / 2. + at.1, w, h);
    ui.clipped(slit, 10. * open, |ui| {
        let zoom = if closing.is_some() { 1. } else { mix(1.7, 1., open) };
        let whole = rect(art.x + at.0, art.y + at.1, art.w, art.h).scaled(zoom);
        ui.picture(whole, 0., &item.cover, 2, 1. + (1. - open) * 0.5, [0.; 4]);
    });
}

pub fn hsl(hue: f32, s: f32, l: f32) -> Color {
    let channel = |n: f32| {
        let k = (n + hue / 30.).rem_euclid(12.);
        l - s * l.min(1. - l) * (k - 3.).min(9. - k).clamp(-1., 1.)
    };
    [channel(0.), channel(8.), channel(4.), 1.]
}

// ---------- Buscador, apariencia y avisos ----------

pub fn field(app: &App, ui: &mut U, which: Field, area: Rect, st: Style, hint: &str) {
    let th = ui.theme;
    ui.field(id(("campo", which)), area, Act::Focus(which));
    let input = &app.inputs[&which];
    let here = app.focus == Some(which);
    let y = area.y + area.h / 2.;
    let before = ui.measure(input.before(), st);
    // Lo que se escribe queda siempre a la vista.
    let shift = (before - area.w + 4.).max(0.);
    app.written.borrow_mut().insert(which, (area.x - shift, st));
    ui.clipped(area, 0., |ui| {
        if input.text.is_empty() {
            ui.write(area.x + 1., y, hint, st, fade(th.mu, 0.85), area.w);
        } else {
            if let Some(range) = input.chosen().filter(|_| here) {
                let (start, end) = (ui.measure(&input.text[..range.start], st), ui.measure(&input.text[..range.end], st));
                ui.fill(rect(area.x - shift + start, y - st.size * 0.75, end - start, st.size * 1.5), 4., fade(th.g, 0.35));
            }
            ui.write(area.x - shift, y, &input.text, st, th.tx, ANY);
        }
        if here && input.chosen().is_none() {
            ui.fill(rect(area.x + before - shift, y - st.size * 0.7, 2., st.size * 1.4), 1., th.g);
        }
    });
}

pub fn finder(app: &mut App, ui: &mut U) {
    let th = ui.theme;
    let Some(f) = &app.finder else { return };
    let t = curve(OUT, ui.since(f.since, 0., 0.28));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fuera"), all, Act::CloseSearch);
    ui.fill(all, 0., rgba(if th.light { 0x00000050 } else { 0x000000a8 }).map_alpha(t));
    let (songs, tiles) = app.found();
    let rows = songs + tiles;
    let w = 660f32.min(ui.w - 60.);
    let typed = !app.inputs[&Field::Search].text.trim().is_empty();
    let past = app.searched().to_vec();
    let extra = if rows > 0 { rows as f32 * 62. + 58. } else if typed { 60. } else if !past.is_empty() { past.len() as f32 * 46. + 50. } else { 0. };
    let h = ui.ease(id("alto buscador"), 72. + extra, 18.);
    let r = rect((ui.w - w) / 2., (ui.h * 0.14).min(130.), w, h);
    ui.group(t, (0., (1. - t) * -18.), mix(0.97, 1., t), r.center(), |ui| {
        ui.float(r, 20., th.pop);
        ui.block(r);
        ui.clipped(r, 20., |ui| {
            ui.icon(LENS, r.x + 31., r.y + 36., 22., 1.8, th.t2);
            field(app, ui, Field::Search, rect(r.x + 58., r.y + 11., w - 170., 50.), n(20.), tr("Canción, artista, álbum o lista"));
            key_hint(ui, r.right() - 20., r.y + 36., "Esc");
            if !app.inputs[&Field::Search].text.is_empty() {
                button(ui, r.right() - 86., r.y + 36., 36., CLOSE, 14., 1.9, th.t2, None, Act::ClearSearch);
            }
            let f = app.finder.as_ref().unwrap();
            for i in 0..rows {
                let row = rect(r.x + 10., r.y + 74. + i as f32 * 62., w - 20., 62.);
                let (cover, name, note, end, act) = if i < songs {
                    let t = &f.page.tracks[i];
                    (&t.cover, &t.name, &t.artists, clock(t.ms), Act::Song(List::Found, i, true))
                } else {
                    let t = &f.page.tiles[i - songs];
                    let kind = match api::split(&t.uri) {
                        Some(("artist", _)) => tr("Artista"),
                        Some(("album", _)) => tr("Álbum"),
                        _ => tr("Lista"),
                    };
                    (&t.cover, &t.name, &t.note, kind.to_owned(), Act::Open(t.clone()))
                };
                let key = id(("hallado", i));
                let hot = ui.hit(key, row, act);
                if i < songs {
                    ui.context(row, Act::Menu(f.page.tracks[i].clone(), false));
                    ui.grip(key, Act::Drag(List::Found, i));
                } else if end != tr("Artista") {
                    ui.grip(key, Act::DragTile(f.page.tiles[i - songs].clone()));
                }
                if i >= songs {
                    list_context(ui, row, &f.page.tiles[i - songs]);
                }
                let on = ui.ease(key, if hot || f.sel == i { 1. } else { 0. }, 20.);
                ui.fill(row, 12., fade(th.ov, on));
                let round = end == tr("Artista");
                ui.cover(rect(row.x + 10., row.y + 9., 44., 44.), if round { 22. } else { 5. }, cover, 0);
                ui.write(row.x + 68., row.y + if round { 31. } else { 21. }, name, m(16.), th.tx, w - 190.);
                if !round {
                    ui.write(row.x + 68., row.y + 43., note, n(14.), th.mu, w - 190.);
                }
                ui.label(row.right() - 12., row.y + 31., &end, n(14.), th.mu, ANY, Align::Right);
            }
            if rows > 0 {
                let y = r.y + 74. + rows as f32 * 62.;
                let row = rect(r.x + 10., y + 4., w - 20., 42.);
                let hot = ui.hit(id("todos"), row, Act::AllResults);
                ui.label(r.center().0, y + 25., tr("Ver todos los resultados"), m(15.), if hot { th.tx } else { th.g }, ANY, Align::Center);
            } else if typed {
                if f.busy {
                    spinner(ui, r.x + 40., r.y + 96.);
                } else {
                    ui.write(r.x + 22., r.y + 92., tr("No hay nada con ese nombre. Prueba con el artista."), n(16.), th.mu, w - 40.);
                }
            } else if !past.is_empty() {
                ui.write(r.x + 22., r.y + 92., tr("Lo que buscaste antes"), n(14.), th.mu, ANY);
                let clear = tr("Borrar todo");
                let wide = ui.measure(clear, m(14.));
                let hot = ui.hit(id("borrar historial"), rect(r.right() - 32. - wide, r.y + 76., wide + 20., 32.), Act::Unsearch(None));
                ui.label(r.right() - 22., r.y + 92., clear, m(14.), if hot { th.tx } else { th.g }, ANY, Align::Right);
                for (i, query) in past.iter().enumerate() {
                    let row = rect(r.x + 10., r.y + 112. + i as f32 * 46., w - 20., 46.);
                    let key = id(("buscado", query));
                    let hot = ui.hit(key, row, Act::Recall(query.clone()));
                    let on = ui.ease(key, if hot || f.sel == i { 1. } else { 0. }, 20.);
                    ui.fill(row, 12., fade(th.ov, on));
                    ui.icon(PAST, row.x + 24., row.y + 23., 19., 1.7, th.mu);
                    ui.write(row.x + 50., row.y + 23., query, m(16.), th.tx, w - 140.);
                    button(ui, row.right() - 24., row.y + 23., 34., CLOSE, 12., 1.8, th.mu, None, Act::Unsearch(Some(query.clone())));
                }
            }
        });
    });
}

trait Alpha {
    fn map_alpha(self, a: f32) -> Color;
}
impl Alpha for Color {
    fn map_alpha(self, a: f32) -> Color {
        fade(self, a)
    }
}

pub fn looks(app: &App, ui: &mut U) {
    let th = ui.theme;
    let Some(since) = app.looks else { return };
    let t = curve(OUT, ui.since(since, 0., 0.3));
    ui.hit(id("fuera"), rect(0., 0., ui.w, ui.h), Act::Looks);
    let side = match app.account.layout {
        1 => 24.,
        2 => 40.,
        _ => (ui.w * 0.278).clamp(330., 400.) + 32.,
    };
    let tab = app.looks_tab;
    let glass = th.glass;
    let (w, h) = (430., match tab {
        // Cada fiesta suma su opción mientras dura.
        0 => 560. + if app.season.xmas { 50. } else { 0. } + if app.season.new_year { ROW + 8. } else { 0. },
        1 => 304.,
        _ => 610. - if cfg!(windows) { 0. } else { ROW },
    });
    let r = rect(ui.w - side - w, 82f32.min(ui.h - h - 10.), w, h);
    ui.group(t, (0., (1. - t) * -18.), mix(0.97, 1., t), (r.right(), r.y), |ui| {
        ui.float(r, 22., th.pop);
        ui.block(r);
        let mut x = r.x + 20.;
        for (i, name) in [tr("Apariencia"), tr("Sonido"), tr("Ajustes")].into_iter().enumerate() {
            let mark = (usize::from(app.looks_tab) == i).then_some(th.g);
            x += chip(ui, x, r.y + 18., name, mark, Act::Tab(i as u8)) + 8.;
        }
        let r = rect(r.x, r.y + 60., w, h - 60.);
        match tab {
            0 => appearance(app, ui, r, glass),
            1 => sound(app, ui, r),
            _ => settings(app, ui, r),
        }
    });
}

fn appearance(app: &App, ui: &mut U, r: Rect, glass: bool) {
    let th = ui.theme;
    ui.write(r.x + 20., r.y + 24., tr("Distribución"), b(17.), th.tx, ANY);
    for i in 0..3 {
        plan(app, ui, i, rect(r.x + 20. + i as f32 * 132.7, r.y + 44., 124.7, 88.));
    }
    ui.write(r.x + 20., r.y + 160., tr("Tema"), b(17.), th.tx, ANY);
    for (i, theme) in THEMES.iter().enumerate() {
        let c = rect(r.x + 20. + (i % 2) as f32 * 199., r.y + 180. + (i / 2) as f32 * 102., 191., 94.);
        swatch(ui, c, i, theme, app.theme() == i);
    }
    let bar = |y: f32| rect(r.x + 20., y, r.w - 40., 24.);
    let y = r.y + 404.;
    ui.write(r.x + 20., y, tr("Transparencia del vidrio"), m(15.), th.tx, ANY);
    if glass {
        let v = app.account.glass;
        ui.label(r.right() - 20., y, &format!("{} %", v + 50), n(14.), th.t2, ANY, Align::Right);
        track_bar(ui, bar(y + 12.), (v + 50) as f32 / 100., Slide::Glass, 5., true);
    } else {
        ui.write(r.x + 20., y + 21., tr("Se cambia con uno de los temas de vidrio."), n(13.), th.mu, ANY);
    }
    let y = y + 48.;
    let size = app.sizing.unwrap_or(app.account.size);
    ui.write(r.x + 20., y, tr("Tamaño de la interfaz"), m(15.), th.tx, ANY);
    ui.label(r.right() - 20., y, &format!("{} %", 100 + size), n(14.), th.t2, ANY, Align::Right);
    track_bar(ui, bar(y + 12.), (size + 20) as f32 / 60., Slide::Size, 5., true);
    let mut y = y + 42.;
    if app.season.xmas {
        y = option(ui, r, y, (fiestas::TREE, tr("Adornos de Navidad"), Some((!app.account.xmas_off, Act::Xmas)), Some((tr("Ver"), Act::Carol))));
    }
    if app.season.new_year {
        option(ui, r, y, (fiestas::BURST, tr("Año Nuevo"), Some((!app.account.new_year_off, Act::NewYear)), Some((tr("Ver"), Act::Toast))));
    }
}

/// Un ajuste: ícono, nombre, llave y botón.
type Row = (&'static str, &'static str, Option<(bool, Act)>, Option<(&'static str, Act)>);
/// Alto de un ajuste.
const ROW: f32 = 50.;

/// Dibuja un ajuste. Devuelve dónde va el siguiente.
fn option(ui: &mut U, r: Rect, y: f32, (icon, name, switch, open): Row) -> f32 {
    let th = ui.theme;
    ui.icon(icon, r.x + 32., y + ROW / 2., 24., 1.7, th.tx);
    let mut end = r.right() - 20.;
    if let Some((on, act)) = switch {
        toggle(ui, r.right() - 64., y + 12., on, act);
        end = r.right() - 76.;
    }
    if let Some((text, act)) = open {
        let wide = ui.measure(text, m(15.)) + 32.;
        end -= wide;
        chip(ui, end, y + 6., text, None, act);
    }
    ui.write(r.x + 56., y + ROW / 2., name, m(15.), th.tx, end - 10. - r.x - 56.);
    y + ROW
}

fn sound(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let a = &app.account;
    let mut y = r.y + 6.;
    for (icon, name, on, act) in [
        (WAVE, tr("Ondas con la música"), !a.waves_off, Act::Waves),
        (SOUND, tr("Sonido al abrir"), !a.chime_off, Act::Chime),
        (WORDS_ICON, tr("Letras"), !a.words_off, Act::WordsOff),
        (FADES, tr("Crossfade"), !a.fade_off, Act::Fade),
    ] {
        y = option(ui, r, y, (icon, name, Some((on, act)), None));
    }
    ui.group(ui_dim(a.fade_off), (0., 0.), 1., (0., 0.), |ui| {
        let bar = rect(r.x + 56., y + 2., r.w - 132., 24.);
        track_bar(ui, bar, f32::from(a.fade - 1) / 11., Slide::Fade, 5., true);
        ui.label(r.right() - 20., y + 14., &tf!("{} s", a.fade), n(14.), th.t2, ANY, Align::Right);
    });
}

fn ui_dim(off: bool) -> f32 {
    if off { 0.4 } else { 1. }
}

fn settings(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let a = &app.account;
    let rows: [Row; 5] = [
        (PAD, tr("Modo juego"), Some((!a.game_off, Act::GameAuto)), Some((tr("Entrar"), Act::Game))),
        (WINDOW, tr("Mini reproductor"), None, Some((tr("Abrir"), Act::Mini))),
        (MOON, tr("Modo ambiente"), Some((!a.ambient_off, Act::AmbientAuto)), Some((tr("Ver"), Act::Ambient))),
        (POWER, if cfg!(windows) { tr("Iniciar con Windows") } else { tr("Iniciar con el sistema") }, Some((app.startup, Act::Startup)), None),
        (RENEW, tr("Actualizar Fluify"), Some((!a.update_off, Act::UpdateAuto)), None),
    ];
    let mut y = r.y + 6.;
    for row in rows {
        y = option(ui, r, y, row);
    }
    let tongue = y;
    ui.icon(GLOBE, r.x + 32., y + ROW / 2., 24., 1.7, th.tx);
    let name = tongue_name();
    let wide = ui.measure(name, m(15.)) + 54.;
    ui.write(r.x + 56., y + ROW / 2., tr("Idioma"), m(15.), th.tx, r.w - wide - 86.);
    let spot = rect(r.right() - 20. - wide, y + 6., wide, 38.);
    let key = id("idiomas");
    let hot = ui.hit(key, spot, Act::Tongues);
    let on = ui.ease(key, f32::from(u8::from(hot || app.tongues.is_some())), 16.);
    if th.glass { ui.card(spot, 19., th.s2) } else { ui.fill(spot, 19., th.s2) }
    ui.fill(spot, 19., fade(th.ov, on));
    ui.write(spot.x + 16., spot.center().1, name, m(15.), th.tx, ANY);
    ui.icon(DOWN, spot.right() - 22., spot.center().1, 14., 2., th.t2);
    y += ROW + 10.;
    ui.line(rect(r.x + 20., y, r.w - 40., 1.), th.ln);

    // La versión, y al lado lo que se puede hacer con ella.
    let (text, act) = if app.update.is_some() { (tr("Instalar"), Act::UpdateNow) } else { (tr("Cambios"), Act::Changes) };
    let wide = ui.measure(text, m(15.)) + 32.;
    let room = r.w - wide - 50.;
    let busy = !a.update_off && !app.update_note.is_empty();
    ui.write(r.x + 20., y + if busy { 24. } else { 34. }, &tf!("Tienes la versión {}", crate::actualizar::CURRENT), b(17.), th.tx, room);
    if busy {
        ui.write(r.x + 20., y + 46., &app.update_note, n(13.), if app.update.is_some() { th.g } else { th.mu }, room);
    }
    chip(ui, r.right() - 20. - wide, y + 15., text, app.update.is_some().then_some(th.g), act);
    y += 68.;
    ui.line(rect(r.x + 20., y, r.w - 40., 1.), th.ln);

    ui.write(r.x + 20., y + 22., &app.memory, n(13.), th.mu, r.w - 40.);
    let mut x = r.x + 20.;
    x += pill(ui, x, y + 40., 42., tr("Reproductor"), None, false, Act::SetUp) + 8.;
    pill(ui, x, y + 40., 42., tr("Cerrar sesión"), None, false, Act::LogOut);
    // Cada cosa en su renglón: juntas no entran.
    let left = app.expires.map(hora::days_to).map(|d| tf!("El reproductor vence en {}.", days(d)));
    for (i, text) in left.into_iter().chain([tr("La música viene de Spotify.").to_owned()]).enumerate() {
        ui.write(r.x + 20., y + 100. + i as f32 * 19., &text, n(13.), th.mu, r.w - 40.);
    }
    tongues(app, ui, spot, tongue);
}

fn tongue_name() -> &'static str {
    let now = crate::idioma::now();
    crate::idioma::all().find(|(code, _)| *code == now).map_or("Español", |(_, name)| name)
}

/// La lista de idiomas. Si algún día no entran todos, se desliza.
fn tongues(app: &App, ui: &mut U, spot: Rect, top: f32) {
    let Some(since) = app.tongues else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(since, 0., 0.2));
    ui.hit(id("fuera idiomas"), rect(0., 0., ui.w, ui.h), Act::Tongues);
    let all: Vec<_> = crate::idioma::all().collect();
    let now = crate::idioma::now();
    let (step, w) = (40., 190.);
    let r = rect(spot.right() - w, top + ROW, w, all.len().min(6) as f32 * step + 12.);
    ui.group(t, (0., (1. - t) * -8.), mix(0.96, 1., t), (spot.right(), top + ROW), |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        let area = r.inset(6.);
        ui.scroll(id("lista de idiomas"), area, |ui, at| {
            for (i, (code, name)) in all.iter().enumerate() {
                let row = rect(area.x, area.y - at + i as f32 * step, area.w, step);
                let key = id(("idioma", code));
                let hot = ui.hit(key, row, Act::Language(code));
                let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
                ui.fill(row, 11., fade(th.ov, on));
                ui.write(row.x + 14., row.center().1, name, m(15.), if *code == now { th.g } else { th.tx }, ANY);
                if *code == now {
                    ui.icon(CHECK, row.right() - 20., row.center().1, 17., 2., th.g);
                }
            }
            all.len() as f32 * step
        });
    });
}

pub fn toggle<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, on: bool, act: A) {
    let th = ui.theme;
    let r = rect(x, y, 44., 26.);
    let key = id(("llave", x as i32, y as i32));
    ui.hit(key, r, act);
    let t = ui.ease(key, f32::from(u8::from(on)), 16.);
    ui.fill(r, 13., blend(th.tr, th.g, t));
    ui.fill(rect(x + 3. + 18. * t, y + 3., 20., 20.), 10., if on { th.on } else { th.tx });
}

/// Dibujo chico de cada distribución.
pub fn plan(app: &App, ui: &mut U, i: usize, r: Rect) {
    let th = ui.theme;
    let key = id(("plano", i));
    let here = app.account.layout.min(2) == i;
    let hot = ui.hit(key, r, Act::Layout(i));
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    ui.fill(r, 14., fade(th.ov, on));
    ui.stroke(r, 14., if here { 2. } else { 1. }, if here { th.g } else { th.ln });
    let box_ = rect(r.x + 12., r.y + 11., r.w - 24., 42.);
    // Lugar y tamaño en partes de cien, y cuánto resalta.
    let parts: &[[f32; 5]] = match i {
        0 => &[[0., 0., 8., 100., 1.], [12., 0., 54., 44., 1.], [12., 54., 54., 46., 0.45], [70., 0., 30., 100., 0.8]],
        1 => &[[0., 0., 50., 52., 1.], [54., 0., 20., 23., 0.5], [54., 29., 20., 23., 0.7], [78., 0., 22., 76., 0.45], [0., 58., 34., 42., 0.6], [38., 58., 36., 42., 0.4]],
        _ => &[[0., 0., 28., 46., 1.], [33., 8., 42., 12., 0.7], [33., 32., 42., 7., 0.5], [0., 56., 22., 44., 0.45], [26., 56., 48., 44., 0.7], [78., 56., 22., 44., 0.45]],
    };
    let ink = if here { th.g } else { th.tx };
    for p in parts {
        let k = (box_.w / 100., box_.h / 100.);
        ui.fill(rect(box_.x + p[0] * k.0, box_.y + p[1] * k.1, p[2] * k.0, p[3] * k.1), 3., fade(ink, p[4]));
    }
    ui.write(r.x + 12., r.bottom() - 18., [tr("Riel"), tr("Bloques"), tr("Escenario")][i], m(14.), th.tx, ANY);
}

/// El nombre de un tema, en el idioma elegido.
fn theme_name(i: usize) -> &'static str {
    [tr("Negro"), tr("Blanco"), tr("Vidrio negro"), tr("Vidrio blanco")][i]
}

pub fn swatch(ui: &mut U, r: Rect, i: usize, theme: &Theme, here: bool) {
    let th = ui.theme;
    let key = id(("tema", i));
    let hot = ui.hit(key, r, Act::Theme(i));
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    ui.fill(r, 14., fade(th.ov, on));
    ui.stroke(r, 14., if here { 2. } else { 1. }, if here { th.g } else { th.ln });
    let box_ = rect(r.x + 8., r.y + 8., r.w - 16., 50.);
    let dark = !theme.light;
    if theme.glass {
        let (a, b) = if dark { (0x1f7a4cff, 0x2c1d52ff) } else { (0x9fe3c0ff, 0xc9b6f0ff) };
        ui.clipped(box_, 10., |ui| ui.shade(box_, rgba(a), rgba(b), true));
    } else {
        ui.fill(box_, 10., theme.bg);
    }
    ui.stroke(box_, 10., 1., rgba(0x80808055));
    let pane = box_.inset(6.);
    let c = match (theme.glass, dark) {
        (true, true) => rgba(0xffffff26),
        (true, false) => rgba(0xffffff99),
        (false, true) => rgb(0x1c1c1c),
        (false, false) => rgb(0xffffff),
    };
    ui.fill(pane, 9., c);
    if theme.glass {
        ui.stroke(pane, 9., 1., rgba(0xffffff80));
    }
    ui.fill(rect(pane.x + 10., pane.y + 11., pane.w * 0.44, 7.), 3.5, theme.tx);
    ui.fill(rect(pane.x + 10., pane.y + 25., pane.w * 0.26, 6.), 3., fade(theme.tx, 0.5));
    ui.fill(rect(pane.right() - 31., pane.y + 11., 20., 20.), 10., theme.g);
    ui.write(r.x + 12., r.bottom() - 18., theme_name(i), m(15.), th.tx, ANY);
}

pub fn notice(app: &App, ui: &mut U) {
    let Some((text, since)) = &app.notice else { return };
    let t = ui.since(*since, 0., app.notice_time().as_secs_f32());
    let length = app.notice_time().as_secs_f32() / 2.8;
    let come = curve(OUT, (t * length / 0.1).min(1.));
    let leave = ((t - 1. + 0.12 / length) * length / 0.12).clamp(0., 1.);
    let label = app.undo.as_ref().map_or("", |u| u.label());
    let back = if label.is_empty() { 0. } else { ui.measure(label, b(15.)) + 36. };
    let w = (ui.measure(text, m(15.)) + 38. + back).min(ui.w - 40.);
    // Sin tapar el reproductor de Bloques ni la barra de canciones elegidas.
    let bar = if app.account.layout == 1 && app.now.item.is_some() && !app.mini { 74. } else { 0. };
    let picks = if app.picks.is_empty() { 0. } else { 62. };
    let r = rect((ui.w - w) / 2., ui.h - 86. - bar - picks, w, 42.);
    // Quieto entre la entrada y la salida: no hace falta dibujar todo ese rato.
    ui.group(come * (1. - leave), (0., (1. - come) * 20.), 1., (0., 0.), |ui| {
        ui.fill(r, 21., ui.theme.tx);
        let c = if ui.theme.light { rgb(0xffffff) } else { rgb(0x000000) };
        ui.label(r.center().0 - back / 2., r.center().1, text, m(15.), c, w - 30. - back, Align::Center);
        if back > 0. {
            let key = id("deshacer");
            let spot = rect(r.right() - back - 6., r.y + 5., back, 32.);
            let hot = ui.hit(key, spot, Act::Undo);
            let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
            ui.fill(spot, 16., fade(c, 0.1 + 0.1 * on));
            ui.label(spot.center().0, spot.center().1, label, b(15.), if ui.theme.light { rgb(0x5bea9c) } else { rgb(0x0a7f49) }, ANY, Align::Center);
        }
    });
}

pub fn days(n: i64) -> String {
    if n == 1 { tr("un día").into() } else { tf!("{} días", n) }
}

/// Aviso que espera una respuesta, abajo a la derecha: el reproductor está por vencer,
/// o hay una versión nueva de Fluify.
fn banner(app: &App, ui: &mut U) {
    let (title, text, yes, act) = if let Some(left) = app.expiring() {
        let title = if left > 0 { tf!("El reproductor vence en {}", days(left)) } else { tr("El reproductor está por vencer").into() };
        (title, tr("Spotify pide renovarlo cada 90 días. Descárgalo ahora y no te quedarás sin música."), tr("Renovarlo"), Act::Renew)
    } else if let Some((release, _)) = app.update.as_ref().filter(|_| !app.hushed.1) {
        let own = crate::instalador::installed_copy();
        let failed = release.version == app.account.tried;
        let text = match (own, failed) {
            (true, false) => tr("Se instala sola cuando cierres Fluify."),
            (true, true) => tr("La última vez no se pudo instalar. Inténtalo de nuevo."),
            _ if cfg!(windows) => tr("Con el instalador, las próximas llegan solas."),
            _ => tr("Descárgala de la página del proyecto."),
        };
        (tf!("Hay una versión nueva, la {}", release.version), text, tr("Instalar ahora"), Act::UpdateNow)
    } else {
        return;
    };
    if app.updating.is_some() || app.big.is_some() || app.changes.is_some() {
        return;
    }
    let th = ui.theme;
    let on = ui.ease_from(id(("aviso", &title)), 0., 1., 8.);
    let low = if app.account.layout == 1 { 118. } else { 20. };
    let (w, h) = (390., 156.);
    let r = rect(ui.w - w - 20., ui.h - h - low, w, h);
    ui.group(on, ((1. - on) * 50., 0.), 1., (0., 0.), |ui| {
        ui.float(r, 20., th.pop);
        ui.block(r);
        ui.icon(RENEW, r.x + 35., r.y + 35., 24., 1.9, th.g);
        ui.write(r.x + 60., r.y + 34., &title, b(17.), th.tx, w - 80.);
        for (i, l) in ui.wrap(text, n(14.), w - 80., 2).iter().enumerate() {
            ui.write(r.x + 60., r.y + 58. + i as f32 * 19., l, n(14.), th.t2, w - 70.);
        }
        let first = pill(ui, r.x + 58., r.bottom() - 54., 40., yes, None, true, act);
        pill(ui, r.x + 66. + first, r.bottom() - 54., 40., tr("Después"), None, false, Act::Hush);
    });
}

/// Fluify se está por cerrar para instalar la versión nueva.
fn updating(app: &App, ui: &mut U) {
    let Some(since) = app.updating else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(since, 0., 0.5));
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);
    ui.fill(all, 0., fade(th.bg, 0.94 * t));
    let (x, y) = all.center();
    ui.group(t, (0., (1. - t) * 20.), 1., (0., 0.), |ui| {
        ui.glow(rect(x - 420., y - 460., 840., 840.), fade(th.g, 0.2));
        ui.logo(x, y - 70., 110.);
        let version = app.update.as_ref().map_or(app.account.tried.as_str(), |u| u.0.version.as_str());
        ui.label(x, y + 26., &tf!("Actualizando a la {}", version), b(30.), th.tx, ANY, Align::Center);
        ui.label(x, y + 62., tr("Fluify se cierra y se vuelve a abrir en un momento."), n(16.), th.t2, ANY, Align::Center);
        spinner(ui, x, y + 104.);
    });
}

// ---------- Configuración ----------

pub fn setup(app: &App, ui: &mut U) {
    let th = ui.theme;
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);
    if app.step == 1 {
        ui.fill(all, 0., th.bg);
        ui.glow(rect(ui.w / 2. - 700., -760., 1400., 1300.), fade(th.g, if th.light { 0.18 } else { 0.16 }));
    } else {
        ui.fill(all, 0., rgba(if th.light { 0x00000060 } else { 0x000000c4 }));
    }
    let (w, h) = (600., if app.renewing { 460. } else { 590. });
    let r = rect((ui.w - w) / 2., ((ui.h - h) / 2.).max(10.), w, h);
    ui.float(r, 24., th.pop);
    let x = r.x + 40.;
    let room = w - 80.;
    // Avance: tres tramos.
    for i in 0..3u8 {
        let k = ui.ease(id(("tramo", i)), f32::from(u8::from(i < app.step)), 8.);
        let part = rect(x + f32::from(i) * (room / 3. + 3.), r.y + 36., room / 3. - 6., 4.);
        ui.fill(part, 2., th.tr);
        ui.fill(rect(part.x, part.y, part.w * k, 4.), 2., fade(th.g, k));
    }
    let mut y = r.y + 78.;
    let (title, intro) = match app.step {
        1 => (tr("Conecta tu cuenta de Spotify"), tr("Tu contraseña se escribe en la página de Spotify. Fluify nunca la ve.")),
        2 if app.renewing => (tr("Renueva el reproductor"), tr("Descarga la versión nueva de Soloist desde Spotify. Mientras tanto, la música sigue sonando.")),
        2 => (tr("Agrega el reproductor"), tr("Soloist es el reproductor oficial de Spotify, sin ventana. Hay que descargarlo una vez y renovarlo cada 90 días.")),
        _ => (tr("Elige Fluify desde Spotify"), tr("Es una sola vez, para que Spotify sepa que este reproductor es tuyo.")),
    };
    ui.write(x, y + 6., title, b(28.), th.tx, room);
    y += 38.;
    for l in ui.wrap(intro, n(15.), room, 3) {
        ui.write(x, y + 8., &l, n(15.), th.t2, room);
        y += 23.;
    }
    y += 20.;
    match app.step {
        1 => {
            step(ui, x, y, 1, tr("Abre el panel de Spotify y crea una app con cualquier nombre."), room);
            pill(ui, x + 40., y + 32., 42., tr("Abrir el panel"), Some(OUTSIDE), false, Act::Web("https://developer.spotify.com/dashboard".into()));
            y += 96.;
            step(ui, x, y, 2, tr("En Redirect URI pega esta dirección y marca Web API."), room);
            let chip = rect(x + 40., y + 32., room - 40., 42.);
            ui.card(chip, 12., th.s2);
            ui.write(chip.x + 16., chip.y + 21., login::REDIRECT, n(15.), th.tx, chip.w - 120.);
            let text = if app.copied { tr("Copiada") } else { tr("Copiar") };
            let hot = ui.hit(id("copiar"), rect(chip.right() - 100., chip.y, 100., 42.), Act::CopyRedirect);
            ui.label(chip.right() - 18., chip.y + 21., text, m(15.), if hot { th.tx } else { th.g }, ANY, Align::Right);
            y += 96.;
            step(ui, x, y, 3, tr("Copia el Client ID de esa app y pégalo aquí."), room);
            box_field(app, ui, Field::ClientId, rect(x + 40., y + 32., room - 40., 46.), tr("32 letras y números"));
        }
        2 => {
            let chosen = app.chosen_player.as_ref().map(|p| tf!("Encontré Soloist en {}", p.display()));
            let text = if let Some(chosen) = &chosen {
                chosen
            } else if app.archive && app.renewing {
                tr("Ya encontré la versión nueva en tu PC.")
            } else if app.renewing {
                if cfg!(windows) { tr("Descarga Soloist para Windows, o elige la carpeta donde está.") } else { tr("Descarga Soloist para Linux, o elige la carpeta donde está.") }
            } else if app.archive {
                tr("Ya encontré Soloist en tu PC.")
            } else if player::installed() {
                tr("Soloist ya está instalado. Si venció, descarga la versión nueva.")
            } else {
                if cfg!(windows) { tr("Descarga Soloist para Windows, o elige la carpeta donde está.") } else { tr("Descarga Soloist para Linux, o elige la carpeta donde está.") }
            };
            step(ui, x, y, if app.archive { 0 } else { 1 }, text, room);
            let next = pill(ui, x + 40., y + 32., 42., tr("Ir a la descarga"), Some(OUTSIDE), false, Act::Web(player::DOWNLOAD_PAGE.into()));
            pill(ui, x + 50. + next, y + 32., 42., tr("Elegir carpeta"), None, false, Act::FindPlayer);
            y += 96.;
            if app.renewing {
                step(ui, x, y, 2, tr("Toca Continuar. Tu clave y tu cuenta siguen siendo las mismas."), room);
            } else {
                step(ui, x, y, 2, tr("Crea una clave de Soloist en tu panel de Spotify."), room);
                pill(ui, x + 40., y + 32., 42., tr("Conseguir la clave"), Some(OUTSIDE), false, Act::Web("https://developer.spotify.com/dashboard/soloist".into()));
                y += 96.;
                step(ui, x, y, 3, if cfg!(windows) { tr("Pégala aquí. Queda cifrada en esta PC.") } else { tr("Pégala aquí. Queda guardada solo en esta PC.") }, room);
                box_field(app, ui, Field::Key, rect(x + 40., y + 32., room - 40., 46.), tr("Clave de Soloist"));
            }
        }
        _ => {
            step(ui, x, y, 1, tr("Abre Spotify en tu teléfono o en esta PC, con tu cuenta."), room);
            y += 52.;
            step(ui, x, y, 2, tr("Que esté en la misma red wifi que esta PC."), room);
            y += 52.;
            step(ui, x, y, 3, tr("Pon una canción, toca el ícono de dispositivos y elige Fluify."), room);
            y += 90.;
            spinner(ui, x + 20., y + 4.);
            let text = if app.now.phase == Phase::Starting { tr("Abriendo el reproductor…") } else { tr("Esperando a que lo elijas") };
            ui.write(x + 50., y, text, m(15.), th.t2, room);
        }
    }
    let low = r.bottom() - 40. - 50.;
    if !app.setup_problem.is_empty() {
        let lines = ui.wrap(&app.setup_problem, n(14.), room, 2);
        let c = if th.light { rgb(0xa8321f) } else { rgb(0xff9b85) };
        for (i, l) in lines.iter().enumerate() {
            ui.write(x, low - 18. - 19. * (lines.len() - 1 - i) as f32, l, n(14.), c, room);
        }
    }
    let mut at = x;
    match app.step {
        1 => {
            let text = if app.logging_in { tr("Sigue en el navegador…") } else { tr("Iniciar sesión") };
            pill(ui, at, low, 50., text, None, true, Act::LogIn);
        }
        2 => {
            let text = if app.installing { tr("Instalando…") } else { tr("Continuar") };
            at += pill(ui, at, low, 50., text, None, true, Act::Install) + 10.;
            pill(ui, at, low, 50., tr("Más tarde"), None, false, Act::Later);
        }
        _ => {
            pill(ui, at, low, 50., tr("Más tarde"), None, false, Act::Later);
        }
    }
    version(app, ui, x + room, low + 25.);
}

/// La versión de Fluify, también antes de configurarlo: tocarla busca otra o instala la que hay.
fn version(app: &App, ui: &mut U, right: f32, y: f32) {
    let th = ui.theme;
    let (text, act) = match &app.update {
        Some((release, _)) => (tf!("Instalar la versión {}", release.version), Act::UpdateNow),
        None if app.checking => (app.update_note.clone(), Act::Nothing),
        None if app.update_note.is_empty() => (tr("Buscar actualizaciones").into(), Act::UpdateLook),
        None => (app.update_note.clone(), Act::UpdateLook),
    };
    let key = id("versión en la configuración");
    let wide = ui.measure(&text, m(13.));
    let hot = ui.hit(key, rect(right - wide - 26., y - 16., wide + 32., 32.), act);
    let on = ui.ease(key, f32::from(u8::from(hot && !app.checking)), 16.);
    let c = blend(if app.update.is_some() { th.g } else { th.mu }, th.tx, on);
    ui.icon(RENEW, right - wide - 15., y, 16., 1.8, c);
    ui.label(right, y, &text, m(13.), c, ANY, Align::Right);
}

pub fn step(ui: &mut U, x: f32, y: f32, number: u32, text: &str, room: f32) {
    let th = ui.theme;
    ui.fill(rect(x, y - 2., 26., 26.), 13., if number == 0 { th.g } else { th.ov });
    if number == 0 {
        ui.icon(CHECK, x + 13., y + 11., 16., 2.4, th.on);
    } else {
        ui.label(x + 13., y + 11., &number.to_string(), m(13.), th.tx, ANY, Align::Center);
    }
    ui.write(x + 40., y + 11., text, m(15.), th.tx, room - 40.);
}

pub fn box_field(app: &App, ui: &mut U, which: Field, r: Rect, hint: &str) {
    let th = ui.theme;
    let here = app.focus == Some(which);
    if th.glass { ui.card(r, 12., th.s2) } else { ui.fill(r, 12., th.s2) }
    ui.stroke(r, 12., if here { 2. } else { 1. }, if here { th.g } else { th.ln });
    field(app, ui, which, rect(r.x + 16., r.y, r.w - 32., r.h), n(16.), hint);
}
