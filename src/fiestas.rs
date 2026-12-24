//! Las fiestas. Navidad: un gorro en el logo, regalos chicos y nieve. Año Nuevo: un bonete, copas,
//! burbujas doradas y, al cambiar el año, los números que se transforman. Cada una aparece sola en
//! sus fechas, y ahí mismo se ofrece en Apariencia para quitarla.

use crate::app::{Act, App};
use crate::idioma::tr;
use crate::tf;
use crate::ui::*;
use crate::view::*;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub const TREE: &str = "M12 3l4.500 6H14l4 5h-3l4 5H5l4-5H6l4-5H7.500zM12 19v2.500";
pub const BURST: &str = "M12 3v4.500M12 16.500V21M3 12h4.500M16.500 12H21M5.600 5.600l3.200 3.200M15.200 15.200l3.200 3.200M18.400 5.600l-3.200 3.200M8.800 15.200l-3.200 3.200";
pub const RED: Color = rgb(0xe5484d);
pub const PINE: Color = rgb(0x1f9d63);
pub const SNOW: Color = rgb(0xf7fbff);
pub const GOLD: Color = rgb(0xffc857);
/// Copos en una ventana común. En una más grande entran más.
const FLAKES: f32 = 46.;

// ---------- Fechas ----------

/// Qué se festeja un día.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Season {
    pub xmas: bool,
    pub new_year: bool,
    /// El año que empieza, o el que acaba de empezar.
    pub year: i32,
    /// Ya empezó.
    pub begun: bool,
}

/// Navidad va del 1 de diciembre al 6 de enero, y Año Nuevo desde el 28 de diciembre.
pub fn season(year: i32, month: u16, day: u16) -> Season {
    let january = month == 1 && day <= 6;
    Season {
        xmas: month == 12 || january,
        new_year: month == 12 && day >= 28 || january,
        year: if month == 12 { year + 1 } else { year },
        begun: january,
    }
}

/// La fecha y la hora de esta PC.
fn local() -> SYSTEMTIME {
    // SAFETY: Windows completa la fecha.
    unsafe {
        let mut t: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        #[cfg(feature = "simulado")]
        if let Ok(fake) = std::env::var("FINGIDO_HOY") {
            use windows_sys::Win32::{Foundation::FILETIME, System::Time::FileTimeToSystemTime};
            static START: OnceLock<Instant> = OnceLock::new();
            let past = START.get_or_init(Instant::now).elapsed().as_nanos() as u64 / 100;
            let at = (crate::hora::parse(&fake) + 11_644_473_600) as u64 * 10_000_000 + past;
            FileTimeToSystemTime(&FILETIME { dwLowDateTime: at as u32, dwHighDateTime: (at >> 32) as u32 }, &mut t);
        }
        t
    }
}

/// El festejo del año nuevo, a pantalla completa.
pub struct Toast {
    since: Instant,
    closing: Option<Instant>,
}

impl App {
    /// Mira la fecha, y dice cuánto falta para volver a mirarla.
    pub fn follow_season(&mut self) -> Duration {
        let t = local();
        self.season = season(i32::from(t.wYear), t.wMonth, t.wDay);
        if self.toast.as_ref().and_then(|t| t.closing).is_some_and(|c| c.elapsed() > LEAVE) {
            self.toast = None;
        }
        let past = (u64::from(t.wHour) * 3600 + u64::from(t.wMinute) * 60 + u64::from(t.wSecond)) * 1000 + u64::from(t.wMilliseconds);
        Duration::from_millis(86_400_000_u64.saturating_sub(past) + 5)
    }

    pub fn xmas(&self) -> bool {
        self.season.xmas && !self.account.xmas_off
    }

    pub fn new_year(&self) -> bool {
        self.season.new_year && !self.account.new_year_off
    }

    /// Empezó el año y todavía no se festejó.
    pub fn toast_due(&self) -> bool {
        self.new_year() && self.season.begun && self.account.greeted < self.season.year
            && self.toast.is_none() && self.step == 0 && self.intro.is_none() && !self.mini && !self.game.on
    }

    pub fn start_toast(&mut self) {
        self.looks = None;
        self.toast = Some(Toast { since: Instant::now(), closing: None });
    }

    pub fn end_toast(&mut self) {
        if let Some(t) = &mut self.toast {
            t.closing.get_or_insert_with(Instant::now);
        }
    }
}

// ---------- Adornos ----------

/// Cuánto se ve cada adorno en este cuadro.
pub fn dress(app: &App, ui: &mut U) {
    ui.xmas = ui.ease(id("navidad"), f32::from(u8::from(app.xmas())), 8.);
    ui.new_year = ui.ease(id("año nuevo"), f32::from(u8::from(app.new_year())), 8.);
}

/// Lo que flota sobre la ventana. Se mueve solo mientras suena algo: en pausa la app vuelve a
/// quedarse quieta.
pub fn air(app: &App, ui: &mut U) {
    snow(app, ui);
    bubbles(app, ui);
}

/// Un número entre 0 y 1, siempre el mismo para cada copo.
fn luck(i: usize, what: u32) -> f32 {
    let mut n = (i as u32).wrapping_mul(0x9e37_79b1) ^ what.wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    ((n ^ (n >> 15)) & 0xffff) as f32 / 65_535.
}

/// Cae despacio y solo mientras suena algo: en pausa la app vuelve a quedarse quieta.
fn snow(app: &App, ui: &mut U) {
    let on = ui.ease(id("nieve"), f32::from(u8::from(app.now.playing && app.xmas() && !app.new_year())), 1.6);
    if on < 0.01 {
        return;
    }
    ui.idle = true;
    let c = if ui.theme.light { rgb(0x7fa6cc) } else { rgb(0xffffff) };
    let (w, h, time) = (ui.w, ui.h, ui.time);
    let count = (FLAKES * (w * h / 1_340_000.).clamp(0.4, 2.)) as usize;
    for i in 0..count {
        // Los más chicos quedan lejos: caen más lento y se ven menos.
        let near = luck(i, 1).powi(2);
        let size = mix(2., 5., near);
        let y = (luck(i, 2) + time * mix(14., 34., near) / (h + 20.)).fract() * (h + 20.) - 10.;
        let x = luck(i, 3) * w + (time * mix(0.3, 0.7, luck(i, 4)) + luck(i, 5) * 6.3).sin() * mix(8., 22., near);
        // Se derriten antes de llegar abajo.
        let end = ((h - y) / (h * 0.25)).clamp(0., 1.);
        ui.fill(rect(x - size / 2., y - size / 2., size, size), size / 2., fade(c, on * end * mix(0.22, 0.5, near)));
    }
}

/// Burbujas doradas que suben, y cada tanto un fuego artificial lejano.
fn bubbles(app: &App, ui: &mut U) {
    let on = ui.ease(id("burbujas"), f32::from(u8::from(app.now.playing && app.new_year())), 1.6);
    if on < 0.01 {
        return;
    }
    ui.idle = true;
    let c = if ui.theme.light { rgb(0xd99a1c) } else { GOLD };
    let (w, h, time) = (ui.w, ui.h, ui.time);
    let count = (FLAKES * (w * h / 1_340_000.).clamp(0.4, 2.)) as usize;
    for i in 0..count {
        let near = luck(i, 11).powi(2);
        let size = mix(2.5, 9., near);
        let k = (luck(i, 12) + time * mix(16., 40., near) / (h + 20.)).fract();
        let y = h + 10. - k * (h + 20.);
        let x = luck(i, 13) * w + (time * mix(0.6, 1.3, luck(i, 14)) + luck(i, 15) * 6.3).sin() * mix(3., 9., near);
        // Se apagan al llegar arriba.
        let a = on * ((1. - k) / 0.35).min(1.) * mix(0.35, 0.8, near);
        ui.fill(rect(x - size / 2., y - size / 2., size, size), size / 2., fade(c, a));
    }
    for i in 0..2 {
        let beat = time / 7. + i as f32 * 0.5;
        let turn = beat as usize * 2 + i;
        let at = (mix(0.12, 0.88, luck(turn, 21)) * w, mix(0.1, 0.45, luck(turn, 22)) * h);
        burst(ui, at, beat.fract() * 7., turn, 110., 0.5 * on);
    }
}

/// Un fuego artificial que se abre, cae un poco y se apaga.
fn burst(ui: &mut U, (x, y): (f32, f32), age: f32, seed: usize, size: f32, a: f32) {
    const LIFE: f32 = 1.7;
    if !(0. ..LIFE).contains(&age) {
        return;
    }
    let colors = [GOLD, ui.theme.g, rgb(0xff7a7a), rgb(0x8ea2ff)];
    let c = colors[seed % colors.len()];
    let light = 1. - age / LIFE;
    if age < 0.35 {
        ui.glow(rect(x - size, y - size, size * 2., size * 2.), fade(c, a * 0.5 * (1. - age / 0.35)));
    }
    const RAYS: usize = 26;
    for i in 0..RAYS {
        let turn = (i as f32 + luck(seed * 31 + i, 31)) / RAYS as f32 * std::f32::consts::TAU;
        let far = size * mix(0.45, 1., luck(seed * 31 + i, 32));
        // Cada chispa deja una estela corta.
        for tail in 0..4 {
            let age = age - tail as f32 * 0.045;
            if age <= 0. {
                break;
            }
            let out = far * (1. - (-3.2 * age).exp());
            let (px, py) = (x + turn.cos() * out, y + turn.sin() * out + 26. * age * age * size / 100.);
            let r = size * 0.021 * light.sqrt() * (1. - tail as f32 * 0.2);
            ui.fill(rect(px - r, py - r, r * 2., r * 2.), r, fade(c, a * light * (1. - tail as f32 * 0.24)));
        }
    }
}

/// Lo que lleva puesto el logo.
pub fn hats<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, size: f32) {
    let (party, xmas) = (ui.new_year, ui.xmas * (1. - ui.new_year));
    if xmas > 0.01 {
        ui.group(xmas, (0., 0.), 1., (0., 0.), |ui| hat(ui, x, y, size));
    }
    if party > 0.01 {
        ui.group(party, (0., 0.), 1., (0., 0.), |ui| cone(ui, x, y, size));
    }
}

/// El gorro de Navidad, apoyado de costado sobre el logo.
fn hat<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, size: f32) {
    let side = size * 0.86;
    let (cx, cy) = (x + size * 0.12, y - size * 0.44);
    let at = |v: f32| (v / 24. - 0.5) * side;
    let white = rgb(0xf7fbff);
    ui.icon("M4.500 17.500C5 9.500 9 4 14.500 4c4 0 6.500 3 7 7.500-1.500-1.800-3-2.300-4.300-1.800C18.300 11.500 18.800 13 19 14.500z", cx, cy, side, 0., rgb(0xe5484d));
    ui.icon("M4.500 18.600L19 15", cx, cy, side, 4.2, white);
    let r = side * 0.105;
    ui.fill(rect(cx + at(21.3) - r, cy + at(12.4) - r, r * 2., r * 2.), r, white);
}

/// El bonete de Año Nuevo.
fn cone<A: Clone>(ui: &mut Ui<A>, x: f32, y: f32, size: f32) {
    let side = size * 0.8;
    let (cx, cy) = (x + size * 0.17, y - size * 0.5);
    let at = |v: f32| (v / 24. - 0.5) * side;
    ui.icon("M3.500 17.500L15.500 3L20.500 21A11 11 0 0 1 3.500 17.500z", cx, cy, side, 0., GOLD);
    ui.icon("M7.500 12.700Q12.500 16 18.700 14.600M11 8.500Q13.500 10 17 9", cx, cy, side, 2.1, rgb(0x7a5cff));
    let r = side * 0.12;
    ui.fill(rect(cx + at(15.5) - r, cy + at(3.) - r, r * 2., r * 2.), r, rgb(0xff6b6b));
}

/// Un regalo apoyado en `base`, con el centro en `x`. Aparece y se va con los adornos.
pub fn gift<A: Clone>(ui: &mut Ui<A>, x: f32, base: f32, size: f32, paper: Color, bow: Color) {
    let on = ui.xmas;
    if on < 0.01 {
        return;
    }
    // Una cinta blanca no se ve sobre los temas claros.
    let bow = if ui.theme.light && bow == SNOW { GOLD } else { bow };
    let s = size;
    ui.group(on, (0., (1. - on) * -8.), 1., (0., 0.), |ui| {
        ui.shadow(rect(x - s * 0.44, base - s * 0.1, s * 0.88, s * 0.1), s * 0.05, s * 0.2, 0., fade(rgb(0), 0.35));
        // El moño, detrás de la tapa.
        ui.icon("M12 21C6 21 2.500 18 3.500 14.500S10 13.500 12 21zM12 21C18 21 21.500 18 20.500 14.500S14 13.500 12 21z", x, base - s * 0.98, s * 0.78, 2.6, bow);
        ui.fill(rect(x - s * 0.43, base - s * 0.62, s * 0.86, s * 0.62), s * 0.07, blend(paper, rgb(0), 0.14));
        ui.fill(rect(x - s * 0.5, base - s * 0.76, s, s * 0.24), s * 0.07, paper);
        ui.fill(rect(x - s * 0.085, base - s * 0.76, s * 0.17, s * 0.76), 0., bow);
    });
}

/// Dos copas que brindan, apoyadas en `base`.
fn glasses<A: Clone>(ui: &mut Ui<A>, x: f32, base: f32, size: f32, on: f32) {
    if on < 0.01 {
        return;
    }
    let line = if ui.theme.light { rgb(0x6b5a2e) } else { SNOW };
    // La punta de los pies queda en 19 de 24.
    let y = base - size * (19.4 / 24. - 0.5);
    ui.group(on, (0., (1. - on) * -8.), 1., (0., 0.), |ui| {
        ui.icon("M5.500 5.800L10.800 7.500L9 11.400A2.500 2.500 0 0 1 4.600 9.800zM18.500 5.800L13.200 7.500L15 11.400A2.500 2.500 0 0 0 19.400 9.800z", x, y, size, 0., GOLD);
        ui.icon("M6.200 3.200L11.600 5L9 11.400A2.500 2.500 0 0 1 4.600 9.800zM6.600 12L4.600 17.800M2.200 17L7 18.800M17.800 3.200L12.400 5L15 11.400A2.500 2.500 0 0 0 19.400 9.800zM17.400 12L19.400 17.800M21.800 17L17 18.800", x, y, size, 1.2, line);
    });
}

/// Lo que va sobre el buscador: un regalo, o las copas cuando llega Año Nuevo.
pub fn on_search<A: Clone>(ui: &mut Ui<A>, x: f32, base: f32) {
    let party = ui.new_year;
    ui.group(1. - party, (0., 0.), 1., (0., 0.), |ui| gift(ui, x, base, 17., RED, SNOW));
    glasses(ui, x, base, 26., party);
}

/// Los dos regalos grandes. Sin los de Navidad, en Año Nuevo van las copas.
pub fn on_shelf<A: Clone>(ui: &mut Ui<A>, x: f32, base: f32, size: f32) {
    gift(ui, x, base, size, PINE, GOLD);
    gift(ui, x + size * 0.89, base, size * 0.69, RED, SNOW);
    let on = ui.new_year * (1. - ui.xmas);
    glasses(ui, x + size * 0.4, base, size * 1.5, on);
}

// ---------- El cambio de año ----------

/// Puntos con los que se dibuja cada número: con tantos se ve como un trazo entero.
const DOTS: usize = 128;
/// Cuándo empieza a transformarse, y cuándo termina.
const MELT: f32 = 2.2;
const DONE: f32 = 3.55;
/// Se va solo.
const STAY: f32 = 10.;
const LEAVE: Duration = Duration::from_millis(1100);

/// El recorrido de cada número, en un lugar de 100 por 160.
const DIGITS: [&str; 10] = [
    "M50 10C78 10 90 45 90 80C90 115 78 150 50 150C22 150 10 115 10 80C10 45 22 10 50 10",
    "M24 40L56 10V150",
    "M14 50C14 24 30 10 51 10C74 10 88 26 88 48C88 82 14 112 14 150H90",
    "M16 28C24 15 38 10 50 10C72 10 84 24 84 43C84 64 68 75 46 75C72 75 88 88 88 110C88 134 72 150 49 150C32 150 18 142 11 128",
    "M72 150V10L10 108H94",
    "M82 10H28L20 74C30 64 40 60 51 60C74 60 88 80 88 105C88 132 72 150 48 150C32 150 18 142 11 130",
    "M78 14C40 22 12 62 12 104C12 134 28 150 50 150C72 150 88 134 88 108C88 84 72 70 52 70C32 70 16 84 12 104",
    "M10 10H90L38 150",
    "M50 74C30 74 17 62 17 42C17 22 30 10 50 10C70 10 83 22 83 42C83 62 70 74 50 74C28 74 12 90 12 112C12 134 28 150 50 150C72 150 88 134 88 112C88 90 72 74 50 74",
    "M22 146C60 138 88 98 88 56C88 26 72 10 50 10C28 10 12 26 12 50C12 74 28 90 48 90C68 90 84 76 88 56",
];

type Trace = [(f32, f32); DOTS];

/// Los números como puntos a la misma distancia, para que uno pueda volverse otro.
fn traces() -> &'static [Trace; 10] {
    static ALL: OnceLock<[Trace; 10]> = OnceLock::new();
    ALL.get_or_init(|| {
        DIGITS.map(|path| {
            use kurbo::ParamCurve;
            let path = kurbo::BezPath::from_svg(path).unwrap_or_default();
            let fine: Vec<kurbo::Point> = path.segments().flat_map(|s| (0..=60).map(move |i| s.eval(f64::from(i) / 60.))).collect();
            let mut walked = vec![0.];
            for pair in fine.windows(2) {
                walked.push(walked[walked.len() - 1] + pair[0].distance(pair[1]));
            }
            let all = walked[walked.len() - 1];
            std::array::from_fn(|i| {
                let goal = all * i as f64 / (DOTS - 1) as f64;
                let p = fine[walked.partition_point(|w| *w < goal).min(fine.len() - 1)];
                (p.x as f32, p.y as f32)
            })
        })
    })
}

/// De 0 a 1, arrancando y frenando suave.
fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * t * (t * (t * 6. - 15.) + 10.)
}

/// Como `soft`, pero se pasa un poco y vuelve.
fn spring(t: f32) -> f32 {
    let t = t.clamp(0., 1.) - 1.;
    1. + 2.7 * t * t * t + 1.7 * t * t
}

fn digits(year: i32) -> [usize; 4] {
    [1000, 100, 10, 1].map(|p| (year / p).rem_euclid(10) as usize)
}

/// Lo que se ve al empezar el año.
pub fn toast(app: &mut App, ui: &mut U) {
    if app.toast_due() {
        app.account.greeted = app.season.year;
        app.save();
        app.start_toast();
    }
    let Some(Toast { since, closing }) = &app.toast else { return };
    let t = since.elapsed().as_secs_f32();
    let gone = closing.map_or(0., |c| (c.elapsed().as_secs_f32() / LEAVE.as_secs_f32()).min(1.));
    let (year, late) = (app.season.year, closing.is_none() && t > STAY);
    ui.moving = true;
    let th = ui.theme;
    let (w, h) = (ui.w, ui.h);
    let all = rect(0., 0., w, h);
    ui.hit(id("festejo"), all, Act::ToastEnd);
    ui.block(all);
    let veil = soft(t / 0.6) * (1. - soft((gone - 0.35) / 0.65));
    ui.fill(all, 0., fade(th.bg, 0.94 * veil));
    let lit = soft((t - DONE) / 0.8);
    ui.glow(rect(w / 2. - w * 0.5, h * 0.42 - w * 0.36, w, w * 0.72), fade(blend(th.g, GOLD, lit), veil * mix(0.16, 0.26, lit)));

    // El primer fuego sale del número que cambió, y los demás alrededor.
    let k = (w * 0.62 / 520.).min(h * 0.4 / 160.);
    let (left, top) = (w / 2. - 260. * k, h * 0.42 - 80. * k);
    let sparks = 1. - gone;
    burst(ui, (left + 465. * k, top + 80. * k), t - DONE + 0.1, 0, 210. * k.max(0.6), 0.9 * sparks);
    for i in 1..13 {
        let at = (mix(0.06, 0.94, luck(i, 41)) * w, mix(0.08, 0.6, luck(i, 42)) * h);
        burst(ui, at, t - DONE - i as f32 * 0.42, i, mix(110., 190., luck(i, 43)), 0.75 * sparks);
    }

    let (old, new) = (digits(year - 1), digits(year));
    let shapes = traces();
    let (pale, deep) = if th.light { (rgb(0x25b377), rgb(0x08713f)) } else { (rgb(0xa5fbcb), rgb(0x22c48a)) };
    let (sun, fire) = if th.light { (rgb(0xe9a820), rgb(0xc96f0a)) } else { (rgb(0xffe59a), rgb(0xffab2e)) };
    for d in 0..4 {
        let changes = old[d] != new[d];
        let sway = (t * 1.5 + d as f32 * 0.8).sin() * 2.2;
        // El golpe del cambio pasa por los demás como una ola.
        let far = (3 - d) as f32;
        let wave = (t - DONE + 0.15 - far * 0.09) / 0.55;
        let jump = if changes || !(0. ..1.).contains(&wave) { 0. } else { (wave * std::f32::consts::PI).sin() * -13. };
        let hit = (t - DONE).max(0.);
        let pop = if changes && hit > 0. { 1. + 0.16 * (-4.5 * hit).exp() * (hit * 13.).cos() } else { 1. };
        for i in 0..DOTS {
            let along = i as f32 / (DOTS - 1) as f32;
            let born = spring((t - 0.45 - d as f32 * 0.14 - along * 0.75) / 0.4);
            if t < 0.45 + d as f32 * 0.14 + along * 0.75 {
                continue;
            }
            let (mut x, mut y) = shapes[old[d]][i];
            let mut fat = 12.5;
            let mut gold = 0.;
            if changes {
                // Cada punto sale un poco después que el anterior, y en el camino se junta como una gota.
                let run = ((t - MELT - along * 0.4) / (DONE - MELT - 0.4)).clamp(0., 1.);
                let go = soft(run);
                let goal = shapes[new[d]][i];
                let bend = (run * std::f32::consts::PI).sin();
                (x, y) = (mix(x, goal.0, go), mix(y, goal.1, go));
                let turn = along * 9. + t * 5.;
                x = mix(x, 50. + turn.cos() * 26., bend * 0.62);
                y = mix(y, 80. + turn.sin() * 30., bend * 0.62);
                fat *= 1. + 0.35 * bend;
                gold = go;
                (x, y) = (50. + (x - 50.) * pop, 80. + (y - 80.) * pop);
            }
            y += sway + jump;
            let (mut px, mut py) = (left + (x + 10. + d as f32 * 133.) * k, top + y * k);
            let mut r = fat * k * born;
            if gone > 0. {
                // Al irse, el trazo se deshace en gotas.
                let n = d * DOTS + i;
                let out = gone * gone;
                let turn = luck(n, 51) * std::f32::consts::TAU;
                px += turn.cos() * out * 190. * luck(n, 52);
                py += turn.sin() * out * 150. * luck(n, 53) - out * 90.;
                r *= 1. - soft(gone);
            }
            if r > 0.2 {
                let slope = (y / 160. * 0.75 + x / 400.).clamp(0., 1.);
                let c = blend(blend(pale, deep, slope), blend(sun, fire, slope), gold);
                ui.fill(rect(px - r, py - r, r * 2., r * 2.), r, c);
            }
        }
    }

    let low = top + 160. * k;
    for (delay, gap, text, style, c) in [
        (DONE + 0.35, 70., tf!("¡Feliz {}!", year), b(50.), th.tx),
        (DONE + 0.75, 120., tr("Que este año suene todavía mejor.").to_owned(), n(21.), th.t2),
    ] {
        let come = soft((t - delay) / 0.7);
        if come > 0. {
            ui.group(come * (1. - soft(gone * 1.6)), (0., (1. - come) * 22.), 1., (0., 0.), |ui| {
                ui.label(w / 2., low + gap, &text, style, c, w - 40., Align::Center);
            });
        }
    }
    if late {
        app.end_toast();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_fiesta_en_sus_fechas() {
        let on = |y, m, d| {
            let s = season(y, m, d);
            (s.xmas, s.new_year, s.year, s.begun)
        };
        assert_eq!(on(2026, 11, 30), (false, false, 2026, false));
        assert_eq!(on(2026, 12, 1), (true, false, 2027, false));
        assert_eq!(on(2026, 12, 27), (true, false, 2027, false));
        assert_eq!(on(2026, 12, 31), (true, true, 2027, false));
        assert_eq!(on(2027, 1, 1), (true, true, 2027, true));
        assert_eq!(on(2027, 1, 6), (true, true, 2027, true));
        assert_eq!(on(2027, 1, 7), (false, false, 2027, false));
    }

    #[test]
    fn los_numeros_se_dibujan_enteros() {
        assert_eq!(digits(2027), [2, 0, 2, 7]);
        for (n, trace) in traces().iter().enumerate() {
            let step = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
            // Ningún hueco más ancho que el trazo.
            assert!(trace.windows(2).all(|p| step(p[0], p[1]) < 12.), "{n}");
            assert!(trace.iter().all(|p| (0. ..=100.).contains(&p.0) && (0. ..=160.).contains(&p.1)), "{n}");
        }
    }
}
