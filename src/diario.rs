//! La página de Bitácora y el resumen animado de cada mes.

use crate::api::Track;
use crate::app::{Act, App};
use crate::api::{Source, Tile};
use crate::app::{List, Place};
use crate::bitacora::Loved;
use crate::hora;
use crate::idioma::tr;
use crate::tf;
use crate::explorar::{EASE, STRIPS};
use crate::text::Style;
use crate::ui::*;
use crate::view::*;
use std::time::{Duration, Instant};

/// Un cuaderno con una onda.
pub const BOOK: &str = "M7 3.500h11.500v17H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM10 9v5M13.500 7.500v8";
const FLAME: &str = "M12 3c.8 3.400 5 5.200 5 10a5 5 0 0 1-10 0c0-2 1-3.200 2-4 .2 1.500.9 2.300 1.700 2.500C10.300 8.500 10.500 5.500 12 3z";
/// Lo que dura cada parte del resumen.
const SCENE: f32 = 6.;
const SCENES: usize = 6;

/// El resumen de un mes, mientras se mira.
pub struct Recap {
    /// Cuándo habría empezado la primera parte.
    pub since: Instant,
    pub opened: Instant,
    pub closing: Option<Instant>,
    /// Primer y último día.
    from: i64,
    to: i64,
}

impl App {
    pub fn diary_place() -> Place {
        Place { source: Some(Source::Diary), title: tr("Bitácora").into(), ..Place::home() }
    }

    /// Los días que se están mirando: la semana, el mes o todo.
    fn diary_days(&self) -> (i64, i64) {
        let today = hora::local().0;
        match self.diary_range {
            0 => (today - 6, today),
            1 => (hora::month_start(today), today),
            _ => (self.diary.first().unwrap_or(today), today),
        }
    }

    /// Pone en la página las canciones de esos días.
    pub fn fill_diary(&mut self) {
        // Las que no llegaron se piden otra vez al volver a entrar.
        self.photos.retain(|_, photo| !photo.is_empty());
        self.gather_photos();
        let (from, to) = self.diary_days();
        let all = self.diary.songs(from, to);
        self.diary_times = all.iter().take(50).map(|s| s.times).collect();
        self.view.tracks = all.into_iter().take(50).map(|s| s.what.clone()).collect();
    }

    /// Busca las fotos que falten: la del artista de la semana y las de los dos resúmenes.
    pub fn gather_photos(&mut self) {
        let today = hora::local().0;
        let now = hora::month_start(today);
        let before = hora::month_start(now - 1);
        for (from, to) in [(today - 6, today), (now, hora::month_end(now)), (before, hora::month_end(before))] {
            let first = self.diary.artists(from, to).into_iter().next().and_then(|a| a.what.artist.clone());
            let Some((uri, _)) = first.filter(|a| !self.photos.contains_key(&a.0)) else { continue };
            let Some(id) = uri.strip_prefix("spotify:artist:").map(str::to_owned) else { continue };
            let Some(api) = self.api.clone() else { return };
            self.photos.insert(uri.clone(), String::new());
            std::thread::spawn(move || {
                let photo = api.photo(&id);
                crate::app::post(move |app| {
                    if !photo.is_empty() {
                        app.photos.insert(uri, photo);
                    }
                });
            });
        }
    }

    pub fn open_recap(&mut self, day: i64) {
        let from = hora::month_start(day);
        let now = Instant::now();
        self.recap = Some(Recap { since: now, opened: now, closing: None, from, to: hora::month_end(day) });
    }

    pub fn recap_step(&mut self, ahead: bool) {
        let Some(r) = &mut self.recap else { return };
        let at = r.since.elapsed().as_secs_f32();
        let scene = (at / SCENE) as usize;
        if ahead && scene + 1 >= SCENES {
            return self.close_recap();
        }
        // Volver recién empezada una parte lleva a la anterior; si no, la empieza otra vez.
        let to = if ahead { scene + 1 } else if at - scene as f32 * SCENE > 1.2 { scene.min(SCENES - 1) } else { scene.min(SCENES).saturating_sub(1) };
        r.since = Instant::now().checked_sub(Duration::from_secs_f32(to as f32 * SCENE)).unwrap_or(r.since);
    }

    pub fn close_recap(&mut self) {
        if let Some(r) = &mut self.recap {
            r.closing.get_or_insert_with(Instant::now);
        }
    }
}

/// Minutos, sin redondear para arriba.
fn minutes(seconds: u32) -> u32 {
    seconds / 60
}

fn long(seconds: u32) -> String {
    let all = minutes(seconds);
    if all < 60 { tf!("{} min", all) } else { tf!("{} h {} min", all / 60, all % 60) }
}

fn times(n: u32) -> String {
    if n == 1 { tr("1 vez").to_owned() } else { tf!("{} veces", n) }
}

fn artist(t: &Track) -> String {
    t.artist.as_ref().map_or_else(|| t.artists.clone(), |a| a.1.clone())
}

/// La foto del artista, o una silueta mientras no hay. Tu música no tiene: va con la portada.
fn face(app: &App, ui: &mut U, r: Rect, t: &Track, size: usize) {
    let photo = match &t.artist {
        Some((uri, _)) if uri.starts_with("spotify:artist:") => app.photos.get(uri).map_or("", String::as_str),
        _ => &t.cover,
    };
    if photo.is_empty() {
        let (th, (x, y)) = (ui.theme, r.center());
        ui.fill(r, r.w / 2., th.s2);
        ui.icon(crate::menu::PERSON, x, y, r.w * 0.42, 1.4, th.mu);
    } else {
        ui.cover(r, r.w / 2., photo, size);
    }
}

/// Cada tarjeta entra un poco después que la anterior.
fn enter(app: &App, ui: &mut U, nth: usize, r: Rect, f: impl FnOnce(&mut U, f32)) {
    let raw = ui.since(app.view.since, nth as f32 * 0.07, 0.6);
    let t = curve(OUT, raw);
    if ui.visible(rect(r.x, r.y, r.w, r.h + 40.)) {
        ui.group(t, (0., (1. - t) * 30.), 1., (0., 0.), |ui| {
            ui.card(r, 16., ui.theme.sf);
            f(ui, raw);
        });
    }
}

/// La página. Devuelve hasta dónde llega.
pub fn page(app: &App, ui: &mut U, x: f32, top: f32, w: f32) -> f32 {
    let th = ui.theme;
    let d = &app.diary;
    let (today, _) = hora::local();
    let gap = 14.;
    let mut y = top;
    if app.account.diary_off || d.is_empty() {
        let text = if app.account.diary_off {
            tr("La Bitácora está apagada. Se prende en Ajustes, General.")
        } else {
            tr("Desde ahora Fluify anota lo que escuchas, solo en esta PC. Pon una canción y vuelve en un rato.")
        };
        for l in ui.wrap(text, n(16.), w, 4) {
            ui.write(x, y + 14., &l, n(16.), th.mu, w);
            y += 26.;
        }
        if d.is_empty() {
            return y;
        }
        y += 14.;
    }
    let r = rect(x, y, w, 212.);
    enter(app, ui, 0, r, |ui, t| today_card(app, ui, r, today, t));
    y += r.h + gap;

    let week = (today - 6, today);
    let (tune, singer) = (d.songs(week.0, week.1).into_iter().next(), d.artists(week.0, week.1).into_iter().next());
    let each = (w - gap * 2.) / 3.;
    // En poco ancho, la racha va arriba y las otras dos debajo; en menos todavía, de a una.
    let half = (w - gap) / 2.;
    let (narrow, thin) = (each < 250., half < 250.);
    let spots: [Rect; 3] = std::array::from_fn(|i| {
        if thin {
            rect(x, y + i as f32 * (158. + gap), w, 158.)
        } else if narrow && i == 0 {
            rect(x, y, w, 158.)
        } else if narrow {
            rect(x + (i - 1) as f32 * (half + gap), y + 158. + gap, half, 158.)
        } else { rect(x + i as f32 * (each + gap), y, each, 158.) }
    });
    enter(app, ui, 1, spots[0], |ui, t| streak_card(app, ui, spots[0], today, t));
    enter(app, ui, 2, spots[1], |ui, _| loved_card(app, ui, spots[1], tr("Tu canción de la semana"), tune.as_ref(), false));
    enter(app, ui, 3, spots[2], |ui, _| loved_card(app, ui, spots[2], tr("Tu artista de la semana"), singer.as_ref(), true));
    y = spots[2].bottom() + gap;

    // El mes que va y el anterior, cuando ya hay algo que contar.
    let now = hora::month_start(today);
    let months: Vec<i64> = [now, hora::month_start(now - 1)].into_iter().filter(|m| d.seconds(*m, hora::month_end(*m)) >= 600).collect();
    let wide = (w - gap * (months.len().max(1) - 1) as f32) / months.len().max(1) as f32;
    for (i, month) in months.iter().enumerate() {
        let r = rect(x + i as f32 * (wide + gap), y, wide, 128.);
        enter(app, ui, 4 + i, r, |ui, _| recap_card(app, ui, r, *month));
    }
    if !months.is_empty() {
        y += 128. + gap;
    }

    let r = rect(x, y, w, 196.);
    enter(app, ui, 6, r, |ui, t| hours_card(app, ui, r, t));
    y += r.h + 34.;

    heading(ui, x, y, tr("Lo que más escuchaste"));
    y += 28.;
    let mut at = x;
    for (i, name) in [tr("Esta semana"), tr("Este mes"), tr("Desde el comienzo")].into_iter().enumerate() {
        let mark = (usize::from(app.diary_range) == i).then_some(th.g);
        at += chip(ui, at, y, name, mark, Act::DiaryRange(i as u8)) + 8.;
    }
    y += 54.;
    if app.view.tracks.is_empty() {
        ui.write(x, y + 14., tr("Todavía no hay canciones en estos días."), n(16.), th.mu, w);
        return y + 40.;
    }
    let most = app.diary_times.iter().copied().max().unwrap_or(1).max(1) as f32;
    let side = 150f32.min(w * 0.22);
    let room = w - side;
    for (i, t) in app.view.tracks.iter().enumerate() {
        let r = rect(x, y, w, 64.);
        if ui.visible(r) {
            let raw = ui.since(app.view.since, 0.3 + (i as f32).min(9.) * 0.035, 0.45);
            let k = curve(OUT, raw);
            ui.group(k, (0., (1. - k) * 22.), 1., (0., 0.), |ui| {
                song(app, ui, rect(x, y, room, 64.), List::View, i, t, crate::columnas::Room::of(room, false));
                let n_ = app.diary_times.get(i).copied().unwrap_or(0);
                ui.label(r.right() - 8., y + 24., &times(n_), m(14.), th.tx, side - 14., Align::Right);
                let long = (side - 34.) * (n_ as f32 / most) * k;
                ui.fill(rect(r.right() - 8. - (side - 34.), y + 40., side - 34., 5.), 2.5, th.tr);
                ui.fill(rect(r.right() - 8. - long, y + 40., long, 5.), 2.5, th.g);
            });
        }
        y += 64.;
    }
    y
}

/// Los minutos de hoy, y los últimos treinta días como una onda.
fn today_card(app: &App, ui: &mut U, r: Rect, today: i64, t: f32) {
    const DAYS: usize = 30;
    let th = ui.theme;
    let d = &app.diary;
    ui.write(r.x + 26., r.y + 34., tr("Hoy"), m(16.), th.t2, ANY);
    let seconds = d.seconds(today, today);
    // Los números suben hasta el de hoy.
    let shown = (minutes(seconds) as f32 * curve(OUT, t)).round() as u32;
    let wide = ui.write(r.x + 24., r.y + 88., &shown.to_string(), Style { track: -0.045, ..b(72.) }, th.tx, ANY);
    ui.write(r.x + 34. + wide, r.y + 104., tr("minutos"), m(18.), th.t2, ANY);
    let yesterday = tf!("Ayer, {}", long(d.seconds(today - 1, today - 1)));
    ui.write(r.x + 26., r.y + 150., &yesterday, n(15.), th.mu, ANY);
    ui.write(r.x + 26., r.y + 176., &tf!("Esta semana, {}", long(d.seconds(today - 6, today))), n(15.), th.mu, ANY);

    let left = r.x + (r.w * 0.36).max(270.);
    let area = rect(left, r.y + 26., r.right() - left - 26., r.h - 74.);
    if area.w < 160. {
        return;
    }
    let all: [u32; DAYS] = std::array::from_fn(|i| { let day = today - (DAYS - 1 - i) as i64; d.seconds(day, day) });
    let most = all.iter().copied().max().unwrap_or(0).max(1800) as f32;
    let step = area.w / DAYS as f32;
    let thick = (step * 0.52).min(12.);
    let mut told = None;
    for (i, seconds) in all.into_iter().enumerate() {
        let spot = rect(area.x + i as f32 * step, area.y - 10., step, area.h + 20.);
        let grow = curve([0.2, 0.9, 0.2, 1.05], ((t * 1.7) - i as f32 * 0.022).clamp(0., 1.));
        let tall = (thick + (area.h - thick) * (seconds as f32 / most).sqrt()) * grow;
        let hot = ui.over(spot);
        let on = ui.ease(id(("día de la bitácora", i)), f32::from(u8::from(hot)), 16.);
        let c = if seconds == 0 { th.tr } else { blend(blend(th.g, th.s2, if i == DAYS - 1 { 0. } else { 0.42 }), th.g, on) };
        let bar = rect(spot.center().0 - thick / 2., area.center().1 - tall / 2., thick, tall.max(thick.min(4.)));
        ui.fill(bar, thick / 2., c);
        if hot {
            told = Some((i, seconds));
        }
    }
    let line = r.bottom() - 26.;
    match told {
        Some((i, seconds)) => {
            let day = today - (DAYS - 1 - i) as i64;
            let text = format!("{} · {}", hora::day_name(day, today), long(seconds));
            ui.label(area.center().0, line, &text, m(14.), th.tx, ANY, Align::Center);
        }
        None => {
            ui.write(area.x, line, tr("Hace 30 días"), n(14.), th.mu, ANY);
            ui.label(area.right(), line, tr("Hoy"), n(14.), th.mu, ANY, Align::Right);
        }
    }
}

fn streak_card(app: &App, ui: &mut U, r: Rect, today: i64, t: f32) {
    let th = ui.theme;
    let d = &app.diary;
    let long = d.streak(today);
    ui.write(r.x + 22., r.y + 27., tr("Racha"), m(15.), th.t2, ANY);
    let warm = rgb(0xffa14a);
    let c = if long > 0 { warm } else { th.mu };
    // La llama respira mientras la racha sigue.
    let puff = if long > 0 && !app.account.calm { 1. + 0.05 * (ui.time * 2.6).sin() } else { 1. };
    ui.group(1., (0., 0.), puff, (r.x + 42., r.y + 84.), |ui| {
        ui.icon(FLAME, r.x + 42., r.y + 72., 38., 0., c);
    });
    let shown = (long as f32 * curve(OUT, t)).round() as u32;
    let wide = ui.write(r.x + 74., r.y + 72., &shown.to_string(), Style { track: -0.03, ..b(40.) }, th.tx, ANY);
    ui.write(r.x + 82. + wide, r.y + 79., if long == 1 { tr("día") } else { tr("días seguidos") }, m(15.), th.t2, r.w - wide - 100.);
    let step = ((r.w - 44.) / 7.).min(38.);
    for i in 0..7 {
        let day = today - 6 + i;
        let on = d.counts(day);
        let (cx, cy) = (r.x + 22. + step * (i as f32 + 0.5), r.bottom() - 32.);
        let k = curve(OUT, ((t * 1.8) - i as f32 * 0.1).clamp(0., 1.));
        let size = (step * 0.36).min(13.) * k;
        ui.fill(rect(cx - size, cy - size, size * 2., size * 2.), size, if on { warm } else { th.tr });
        ui.label(cx, cy, hora::weekday(day), b(12.), if on { rgb(0x2a1500) } else { th.mu }, ANY, Align::Center);
    }
}

/// La canción o el artista de la semana.
fn loved_card(app: &App, ui: &mut U, r: Rect, title: &str, loved: Option<&Loved<&Track>>, person: bool) {
    let th = ui.theme;
    ui.write(r.x + 22., r.y + 27., title, m(15.), th.t2, r.w - 40.);
    let Some(Loved { what: t, times: n_, seconds }) = loved else {
        ui.write(r.x + 22., r.y + 84., tr("Todavía nada"), n(16.), th.mu, r.w - 40.);
        return;
    };
    let act = match &t.artist {
        Some((uri, name)) if person && uri.starts_with("spotify:artist:") => Act::Open(Tile { uri: uri.clone(), name: name.clone(), ..Tile::default() }),
        _ if person => Act::Nothing,
        _ => Act::DiaryPlay,
    };
    let key = id(("lo más de la semana", person));
    let hot = ui.hit(key, r, act);
    let on = ui.ease(key, f32::from(u8::from(hot)), 14.);
    ui.fill(r, 16., fade(th.ov, on));
    let art = rect(r.x + 22., r.y + 48., 88., 88.);
    let round = if person { 44. } else { 10. };
    ui.shadow(art, round, 18., 8., fade(th.sh, 0.4 * on));
    ui.group(1., (0., 0.), mix(1., 1.05, on), art.center(), |ui| {
        if person { face(app, ui, art, t, 1) } else { ui.cover(art, round, &t.cover, 1) }
    });
    let left = art.right() + 16.;
    let room = r.right() - left - 16.;
    let name = if person { artist(t) } else { t.name.clone() };
    let lines = ui.wrap(&name, b(18.), room, 2);
    let mut y = art.center().1 - if lines.len() > 1 { 24. } else { 12. };
    for l in lines.iter().take(2) {
        ui.write(left, y, l, b(18.), th.tx, room);
        y += 23.;
    }
    let note = if person { long(*seconds) } else { format!("{} · {}", t.artists, times(*n_)) };
    ui.write(left, y + 2., &note, n(14.), th.mu, room);
}

/// La entrada al resumen de un mes, con las portadas de lo que más sonó.
fn recap_card(app: &App, ui: &mut U, r: Rect, month: i64) {
    let key = id(("resumen", month));
    let hot = ui.hit(key, r, Act::Recap(month));
    let at = ui.glide(key, f32::from(u8::from(hot)), 0.6);
    let on = curve(EASE, at);
    let white = rgb(0xffffff);
    let songs = app.diary.songs(month, hora::month_end(month));
    ui.fill(r, 16., rgb(0x0d3322));
    if let Some(first) = songs.first() {
        let shift: [f32; STRIPS] = std::array::from_fn(|i| {
            let own = curve(EASE, (at * 1.4 - i as f32 * 0.08).clamp(0., 1.));
            (1. - own) * if i % 2 == 0 { -0.15 } else { 0.15 }
        });
        ui.strips(r, 16., &first.what.cover, mix(0.5, 0.7, on), &shift);
    }
    ui.veil(r, 16., [0., 0., 0., 0.25], [0., 0., 0., 0.7]);
    ui.write(r.x + 24., r.y + 48., &tf!("Tu {}", hora::month_name(month)), Style { track: -0.03, ..b(30.) }, white, r.w - 120.);
    ui.write(r.x + 24., r.y + 84., tr("Mira el resumen del mes"), m(15.), fade(white, 0.85), r.w - 120.);
    let c = (r.right() - 52., r.center().1);
    let size = mix(27., 30., on);
    ui.fill(rect(c.0 - size, c.1 - size, size * 2., size * 2.), size, ui.theme.g);
    ui.icon(PLAY, c.0 + 1., c.1, 23., 0., ui.theme.on);
}

/// A qué horas suena la música.
fn hours_card(app: &App, ui: &mut U, r: Rect, t: f32) {
    let th = ui.theme;
    let (from, to) = app.diary_days();
    let all = app.diary.hours(from, to);
    ui.write(r.x + 24., r.y + 30., tr("Tus horas"), b(17.), th.tx, ANY);
    let top = (0..24).max_by_key(|h| (all[*h], std::cmp::Reverse(*h))).filter(|h| all[*h] > 0);
    if let Some(h) = top {
        ui.label(r.right() - 24., r.y + 30., &tf!("Cuando más escuchas: a las {}:00", h), n(15.), th.t2, r.w - 160., Align::Right);
    }
    bars(ui, rect(r.x + 24., r.y + 54., r.w - 48., r.h - 94.), all, t, true);
    let step = (r.w - 48.) / 24.;
    for h in [0, 6, 12, 18] {
        ui.label(r.x + 24. + step * (h as f32 + 0.5), r.bottom() - 20., &format!("{h}:00"), n(13.), th.mu, ANY, Align::Center);
    }
}

/// Las 24 horas, de la noche al día y a la noche.
fn bars(ui: &mut U, area: Rect, all: [u32; 24], t: f32, live: bool) {
    let th = ui.theme;
    let most = all.iter().copied().max().unwrap_or(0).max(600) as f32;
    let step = area.w / 24.;
    let thick = (step * 0.62).min(26.);
    let (night, noon) = (rgb(0x7c8cff), rgb(0xffc65c));
    for (h, seconds) in all.into_iter().enumerate() {
        let sun = 1. - ((h as f32 - 13.).abs() / 9.).min(1.);
        let grow = curve(OUT, (t * 1.6 - h as f32 * 0.025).clamp(0., 1.));
        let tall = (5. + (area.h - 5.) * seconds as f32 / most) * grow;
        let spot = rect(area.x + h as f32 * step, area.y, step, area.h);
        let hot = live && ui.over(spot);
        let on = if live { ui.ease(id(("hora de la bitácora", h)), f32::from(u8::from(hot)), 16.) } else { 0. };
        let c = if seconds == 0 { th.tr } else { blend(blend(night, noon, sun), rgb(0xffffff), on * 0.35) };
        let bar = rect(spot.center().0 - thick / 2., area.bottom() - tall, thick, tall);
        ui.fill(bar, (thick / 2.).min(tall / 2.), c);
        if hot && seconds > 0 {
            ui.label(spot.center().0.clamp(area.x + 30., area.right() - 30.), bar.y - 12., &long(seconds), m(13.), th.tx, ANY, Align::Center);
        }
    }
}

// ---------- El resumen ----------

/// Entra, se queda y sale. De 0 a 1.
fn stay(at: f32, from: f32) -> f32 {
    let last = ((SCENE - at) / 0.45).clamp(0., 1.);
    curve(OUT, ((at - from) / 0.7).clamp(0., 1.)).min(last)
}

pub fn recap(app: &mut App, ui: &mut U) {
    if app.recap.as_ref().and_then(|r| r.closing).is_some_and(|c| c.elapsed() > Duration::from_millis(350)) {
        app.recap = None;
    }
    let Some(r) = &app.recap else { return };
    let (from, to) = (r.from, r.to);
    let total = r.since.elapsed().as_secs_f32();
    if total > SCENE * SCENES as f32 && r.closing.is_none() {
        app.close_recap();
    }
    let Some(r) = &app.recap else { return };
    let out = r.closing.map_or(1., |c| 1. - curve(EASE, (c.elapsed().as_secs_f32() / 0.35).min(1.)));
    let come = curve(OUT, (r.opened.elapsed().as_secs_f32() / 0.5).min(1.)) * out;
    // Todo se mueve todo el tiempo: va a la velocidad de la pantalla.
    ui.moving = true;
    let app = &*app;
    let d = &app.diary;
    let songs = d.songs(from, to);
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);
    let scene = ((total / SCENE) as usize).min(SCENES - 1);
    let at = (total - scene as f32 * SCENE).min(SCENE);
    let (white, soft) = (rgb(0xffffff), fade(rgb(0xffffff), 0.72));
    ui.group(come, (0., 0.), mix(1.03, 1., come), all.center(), |ui| {
        ui.fill(all, 0., rgb(0x050706));
        backdrop(app, ui, &songs, scene, total);
        // Cada mitad de la pantalla lleva a una parte.
        ui.hit(id("resumen atrás"), rect(0., 0., ui.w * 0.3, ui.h), Act::RecapStep(false));
        ui.hit(id("resumen adelante"), rect(ui.w * 0.3, 0., ui.w * 0.7, ui.h), Act::RecapStep(true));
        let k = (ui.h / 900.).min(ui.w / 1200.).clamp(0.55, 1.4);
        let mid = all.center();
        let big = |size: f32| Style { track: -0.045, ..b((size * k).round()) };
        let say = |ui: &mut U, from: f32, y: f32, text: &str, st: Style, c: Color| {
            let t = if scene == SCENES - 1 { curve(OUT, ((at - from) / 0.7).clamp(0., 1.)) } else { stay(at, from) };
            ui.group(t, (0., (1. - t) * 34. * k), 1., (0., 0.), |ui| {
                ui.label(mid.0, y, text, st, c, ui.w - 80., Align::Center);
            });
        };
        let month = hora::month_name(from);
        match scene {
            0 => {
                say(ui, 0.3, mid.1 - 60. * k, tr("Así sonó"), big(40.), soft);
                say(ui, 0.6, mid.1 + 30. * k, &tf!("tu {}", month), big(120.), white);
            }
            1 => {
                let seconds = d.seconds(from, to);
                let up = curve([0.1, 0.7, 0.2, 1.], ((at - 0.4) / 2.2).clamp(0., 1.));
                say(ui, 0.2, mid.1 - 150. * k, tr("Escuchaste"), big(34.), soft);
                say(ui, 0.4, mid.1 - 20. * k, &((minutes(seconds) as f32 * up).round() as u32).to_string(), big(190.), ui.theme.g);
                say(ui, 0.6, mid.1 + 110. * k, tr("minutos de música"), big(34.), white);
                let days = d.active(from, to);
                let text = if days == 1 { tr("en un solo día").to_owned() } else { tf!("en {} días distintos", days) };
                say(ui, 2.4, mid.1 + 165. * k, &text, n((24. * k).round()), soft);
            }
            2 => {
                let Some(first) = songs.first() else { return };
                let t = stay(at, 0.5);
                let side = 330. * k;
                let art = rect(mid.0 - side / 2., mid.1 - side * 0.72, side, side);
                say(ui, 0.1, art.y - 48. * k, tr("La canción que más repetiste"), big(30.), soft);
                ui.group(t, (0., (1. - t) * 60. * k), mix(0.8, 1. + at * 0.006, t), art.center(), |ui| {
                    ui.shadow(art, 18. * k, 70. * k, 30. * k, fade(rgb(0x000000), 0.7));
                    ui.cover(art, 18. * k, &first.what.cover, 2);
                });
                say(ui, 0.9, art.bottom() + 58. * k, &first.what.name, big(48.), white);
                say(ui, 1.1, art.bottom() + 104. * k, &first.what.artists, m((24. * k).round()), soft);
                say(ui, 1.6, art.bottom() + 150. * k, &times(first.times), big(28.), ui.theme.g);
            }
            3 => {
                let five = songs.len().min(5);
                let row = 96. * k;
                let top = mid.1 - row * five as f32 / 2. + 30. * k;
                say(ui, 0.1, top - 56. * k, tr("Tus canciones del mes"), big(38.), white);
                let wide = (640. * k).min(ui.w - 60.);
                for (i, s) in songs.iter().take(5).enumerate() {
                    // Aparecen de la última a la primera.
                    let t = stay(at, 0.4 + (five - 1 - i) as f32 * 0.35);
                    let r = rect(mid.0 - wide / 2., top + i as f32 * row, wide, row - 12. * k);
                    ui.group(t, ((1. - t) * if i % 2 == 0 { -80. } else { 80. }, 0.), 1., (0., 0.), |ui| {
                        ui.fill(r, 16. * k, fade(white, if i == 0 { 0.17 } else { 0.08 }));
                        ui.label(r.x + 36. * k, r.center().1, &(i + 1).to_string(), big(30.), if i == 0 { ui.theme.g } else { soft }, ANY, Align::Center);
                        let side = r.h - 16. * k;
                        ui.cover(rect(r.x + 68. * k, r.y + 8. * k, side, side), 8. * k, &s.what.cover, 1);
                        let left = r.x + 84. * k + side;
                        let room = r.right() - left - 120. * k;
                        ui.write(left, r.center().1 - 12. * k, &s.what.name, b((21. * k).round()), white, room);
                        ui.write(left, r.center().1 + 15. * k, &s.what.artists, n((16. * k).round()), soft, room);
                        ui.label(r.right() - 22. * k, r.center().1, &times(s.times), m((17. * k).round()), soft, ANY, Align::Right);
                    });
                }
            }
            4 => {
                let artists = d.artists(from, to);
                let Some(first) = artists.first() else { return };
                let t = stay(at, 0.5);
                let side = 320. * k;
                let art = rect(mid.0 - side / 2., mid.1 - side * 0.7, side, side);
                say(ui, 0.1, art.y - 50. * k, tr("Quien más te acompañó"), big(30.), soft);
                for i in 0..3 {
                    // Anillos que se abren desde la foto.
                    let ring = ((at * 0.35 + i as f32 / 3.) % 1.) * t;
                    let r = art.scaled(1. + ring * 0.7);
                    ui.stroke(r, r.w / 2., 2. * k, fade(ui.theme.g, (1. - ring) * 0.5 * t));
                }
                ui.group(t, (0., 0.), mix(0.7, 1., t), art.center(), |ui| face(app, ui, art, first.what, 2));
                say(ui, 0.9, art.bottom() + 72. * k, &artist(first.what), big(60.), white);
                say(ui, 1.3, art.bottom() + 128. * k, &long(first.seconds), big(28.), ui.theme.g);
            }
            _ => {
                let hours = d.hours(from, to);
                let top = (0..24).max_by_key(|h| hours[*h]).unwrap_or(0);
                let name = match top { 6..=11 => tr("Lo tuyo es la mañana"), 12..=18 => tr("Lo tuyo es la tarde"), 19..=23 => tr("Lo tuyo es la noche"), _ => tr("Lo tuyo es la madrugada") };
                say(ui, 0.1, mid.1 - 230. * k, name, big(54.), white);
                say(ui, 0.4, mid.1 - 170. * k, &tf!("Cuando más escuchas: a las {}:00", top), m((24. * k).round()), soft);
                let wide = (760. * k).min(ui.w - 80.);
                let area = rect(mid.0 - wide / 2., mid.1 - 110. * k, wide, 200. * k);
                bars(ui, area, hours, ((at - 0.5) / 1.4).clamp(0., 1.), false);
                let best = d.longest();
                let text = if best == 1 { tr("Tu racha más larga: un día").to_owned() } else { tf!("Tu racha más larga: {} días", best) };
                say(ui, 1.8, mid.1 + 150. * k, &text, big(28.), rgb(0xffa14a));
                say(ui, 2.4, mid.1 + 205. * k, &tf!("Hasta el resumen de {}", hora::month_name(to + 1)), m((20. * k).round()), soft);
            }
        }
        // Por dónde va.
        let wide = (420f32).min(ui.w - 220.);
        let each = wide / SCENES as f32;
        for i in 0..SCENES {
            let bar = rect(mid.0 - wide / 2. + i as f32 * each + 3., 34., each - 6., 4.);
            ui.fill(bar, 2., fade(white, 0.22));
            let part = ((total - i as f32 * SCENE) / SCENE).clamp(0., 1.);
            ui.fill(rect(bar.x, bar.y, bar.w * part, bar.h), 2., white);
        }
        button(ui, 46., 46., 44., CLOSE, 17., 2., white, Some(fade(white, 0.12)), Act::RecapEnd);
    });
}

/// Las portadas del mes, en columnas que suben y bajan despacio detrás de todo.
fn backdrop(app: &App, ui: &mut U, songs: &[Loved<&Track>], scene: usize, total: f32) {
    let mut covers: Vec<&str> = Vec::new();
    for s in songs {
        if !s.what.cover.is_empty() && !covers.contains(&s.what.cover.as_str()) {
            covers.push(&s.what.cover);
        }
        if covers.len() == 12 {
            break;
        }
    }
    if covers.is_empty() {
        return;
    }
    // En la entrada se ven bien; después quedan muy atrás.
    let light = ui.glide(id("fondo del resumen"), if scene == 0 { 0.42 } else { 0.13 }, 1.2);
    let cols = 6;
    let side = ui.w / cols as f32;
    let rows = (ui.h / side).ceil() as i32 + 1;
    let move_ = if app.account.calm { 0. } else { total * 16. };
    for c in 0..cols {
        let way = if c % 2 == 0 { 1. } else { -1. };
        let slide = (move_ * way + c as f32 * side * 0.37).rem_euclid(side);
        let passed = ((move_ * way + c as f32 * side * 0.37) / side).floor() as i64;
        for r in -1..rows {
            let nth = (r as i64 - passed + c as i64 * 5).rem_euclid(covers.len() as i64) as usize;
            let spot = rect(c as f32 * side + 5., r as f32 * side + slide + 5., side - 10., side - 10.);
            ui.group(light, (0., 0.), 1., (0., 0.), |ui| ui.cover(spot, 14., covers[nth], 1));
        }
    }
    let all = rect(0., 0., ui.w, ui.h);
    ui.shade(all, fade(rgb(0x04140c), 0.35), fade(rgb(0x000000), 0.85), false);
}
