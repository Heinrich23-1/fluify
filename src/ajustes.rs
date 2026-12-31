//! Los ajustes: una página entera, con sus secciones a la izquierda.

use crate::app::{Act, App};
use crate::fiestas;
use crate::hora;
use crate::idioma::tr;
use crate::store::BAND;
use crate::text::Style;
use crate::tf;
use crate::ui::*;
use crate::view::*;
use std::time::Duration;

/// Alto de un ajuste.
const ROW: f32 = 60.;
/// Lo que sobra arriba y abajo de una barra del ecualizador, para que entre el botón.
pub const EDGE: f32 = 14.;
/// Las frecuencias de las seis bandas.
const TONES: [&str; 6] = ["60 Hz", "150 Hz", "400 Hz", "1 kHz", "2,4 kHz", "15 kHz"];

const BRUSH: &str = "M12 4a8 8 0 1 0 0 16c1.500 0 1.800-1.200 1.200-2.200-.700-1.200 0-2.500 1.500-2.500H17a3 3 0 0 0 3-3C20 7.500 16.500 4 12 4zM8 11.500h.01M10.500 8h.01M14.500 8.200h.01";
const EQ: &str = "M6 4v16M12 4v16M18 4v16M3.800 9h4.400M9.800 15h4.400M15.800 7.500h4.400";
const INFO: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 11v5M12 8.200h.01";
const LEAF: &str = "M5 19c0-9 5-14 15-14 0 10-5 14.500-12 13M5 19c2-5 5-8 9-9.500";

/// Un ajuste: ícono, nombre, llave y botón.
type Row = (&'static str, &'static str, Option<(bool, Act)>, Option<(&'static str, Act)>);

/// Ya tapa todo: no hace falta dibujar lo de abajo.
pub fn covers(app: &App) -> bool {
    app.looks.is_some_and(|since| app.account.calm || since.elapsed() > Duration::from_millis(500))
}

pub fn draw(app: &App, ui: &mut U) {
    let Some(since) = app.looks else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(since, 0., 0.4));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fondo ajustes"), all, Act::Nothing);
    ui.group(t, (0., 0.), 1., (0., 0.), |ui| {
        ui.fill(all, 0., th.bg);
        if th.glass {
            ui.wall();
        }
    });
    let side = if ui.w < 1000. { 214. } else { 280. };
    ui.group(t, ((1. - t) * -40., 0.), 1., (0., 0.), |ui| menu(app, ui, rect(0., 0., side, ui.h)));
    let tab = app.looks_tab.min(4);
    let gap = if ui.w < 1000. { 26. } else { 56. };
    let w = (ui.w - side - gap * 2.).min(860.);
    let x = side + gap + ((ui.w - side - gap * 2. - w) / 2.).min(60.);
    let body = rect(side, 0., ui.w - side, ui.h);
    // Cada sección entra desde abajo, un renglón después del otro.
    let come = curve(OUT, ui.since(app.looks_since.max(since), 0., 0.45));
    let mut spot = None;
    ui.scroll(id(("ajustes", tab)), body, |ui, at| {
        let mut y = 40. - at;
        ui.group(t * come, (0., (1. - come) * 26.), 1., (0., 0.), |ui| {
            ui.write(x, y + 34., title(tab), Style { track: -0.035, ..b(38.) }, th.tx, w);
            y += 82.;
            y = match tab {
                0 => appearance(app, ui, x, y, w),
                1 => sound(app, ui, x, y, w),
                2 => equalizer(app, ui, x, y, w),
                3 => general(app, ui, x, y, w, &mut spot),
                _ => about(app, ui, x, y, w),
            };
        });
        y + at + 40.
    });
    if let Some(spot) = spot {
        tongues(app, ui, spot);
    }
}

fn title(tab: u8) -> &'static str {
    match tab {
        0 => tr("Apariencia"),
        1 => tr("Sonido"),
        2 => tr("Ecualizador"),
        3 => tr("General"),
        _ => "Fluify",
    }
}

fn menu(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    if th.glass { ui.card(r, 0., th.sf) } else { ui.line(rect(r.right() - 1., 0., 1., r.h), th.ln) }
    button(ui, r.x + 42., 54., 44., BACK, 20., 1.8, th.tx, Some(th.s2), Act::Looks);
    ui.write(r.x + 76., 54., tr("Ajustes"), b(23.), th.tx, r.w - 84.);
    let top = 104.;
    let tab = app.looks_tab.min(4);
    // La marca verde se desliza hasta la sección elegida.
    let y = ui.ease(id("sección de ajustes"), f32::from(tab) * 52., 16.);
    let mark = rect(r.x + 16., top + y, r.w - 32., 46.);
    ui.fill(mark, 14., fade(th.g, 0.14));
    ui.fill(rect(mark.x, mark.y + 13., 3., 20.), 1.5, th.g);
    for (i, icon) in [BRUSH, SOUND, EQ, GEAR, INFO].into_iter().enumerate() {
        let row = rect(r.x + 16., top + i as f32 * 52., r.w - 32., 46.);
        let key = id(("sección", i));
        let hot = ui.hit(key, row, Act::Tab(i as u8));
        let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
        ui.fill(row, 14., fade(th.ov, on));
        let c = if usize::from(tab) == i { th.g } else { blend(th.t2, th.tx, on) };
        ui.icon(icon, row.x + 27. + 2. * on, row.center().1, 21., 1.7, c);
        ui.write(row.x + 50. + 2. * on, row.center().1, title(i as u8), m(16.), c, row.w - 56.);
    }
    // Lo que suena, para probar los cambios sin salir.
    let Some(item) = &app.now.item else { return };
    if r.h < 470. {
        return;
    }
    let c = rect(r.x + 16., r.bottom() - 84., r.w - 32., 68.);
    ui.card(c, 14., th.sf);
    ui.cover(rect(c.x + 10., c.y + 10., 48., 48.), 8., &item.cover, 0);
    let room = c.w - 122.;
    ui.write(c.x + 68., c.y + 25., &item.name, m(15.), th.tx, room);
    ui.write(c.x + 68., c.y + 45., &item.artists, n(13.), th.mu, room);
    go(ui, id("tocar ajustes"), c.right() - 29., c.center().1, 38., if app.now.playing { PAUSE } else { PLAY }, Act::Toggle);
}

/// Un grupo de ajustes sobre una tarjeta. Devuelve dónde sigue lo demás.
fn card(ui: &mut U, x: f32, y: f32, w: f32, h: f32) -> f32 {
    let c = ui.theme.sf;
    ui.card(rect(x, y, w, h), 18., c);
    y + h + 16.
}

/// Dibuja un ajuste. Devuelve dónde va el siguiente.
fn option(ui: &mut U, x: f32, y: f32, w: f32, (icon, name, switch, open): Row) -> f32 {
    let th = ui.theme;
    let line = y + ROW / 2.;
    ui.icon(icon, x + 36., line, 24., 1.7, th.tx);
    let mut end = x + w - 22.;
    if let Some((on, act)) = switch {
        toggle(ui, x + w - 66., line - 13., on, act);
        end = x + w - 80.;
    }
    if let Some((text, act)) = open {
        end -= ui.measure(text, m(15.)) + 32.;
        chip(ui, end, line - 19., text, None, act);
    }
    ui.write(x + 66., line, name, m(16.), th.tx, end - x - 78.);
    y + ROW
}

/// Varios ajustes en una tarjeta.
fn options(ui: &mut U, x: f32, y: f32, w: f32, rows: Vec<Row>, more: f32) -> f32 {
    let end = card(ui, x, y, w, rows.len() as f32 * ROW + 12. + more);
    let mut line = y + 6.;
    for row in rows {
        line = option(ui, x, line, w, row);
    }
    end
}

fn appearance(app: &App, ui: &mut U, x: f32, mut y: f32, w: f32) -> f32 {
    let th = ui.theme;
    let a = &app.account;
    ui.write(x, y + 8., tr("Distribución"), b(18.), th.tx, ANY);
    let each = (w - 28.) / 3.;
    for i in 0..3 {
        plan(app, ui, i, rect(x + i as f32 * (each + 14.), y + 30., each, 132.));
    }
    y += 196.;
    ui.write(x, y + 8., tr("Tema"), b(18.), th.tx, ANY);
    let cols = if w < 640. { 2 } else { 4 };
    let each = (w - 14. * (cols - 1) as f32) / cols as f32;
    for (i, theme) in THEMES.iter().enumerate() {
        let r = rect(x + (i % cols) as f32 * (each + 14.), y + 30. + (i / cols) as f32 * 126., each, 112.);
        swatch(ui, r, i, theme, app.theme() == i);
    }
    y += 176. + if cols == 2 { 126. } else { 0. };
    let next = card(ui, x, y, w, 148.);
    ui.write(x + 24., y + 26., tr("Transparencia del vidrio"), m(16.), th.tx, ANY);
    if th.glass {
        ui.label(x + w - 24., y + 26., &format!("{} %", a.glass + 50), n(15.), th.t2, ANY, Align::Right);
        track_bar(ui, rect(x + 24., y + 38., w - 48., 24.), (a.glass + 50) as f32 / 100., Slide::Glass, 5., true);
    } else {
        ui.write(x + 24., y + 49., tr("Se cambia con uno de los temas de vidrio."), n(14.), th.mu, w - 48.);
    }
    let size = app.sizing.unwrap_or(a.size);
    ui.write(x + 24., y + 92., tr("Tamaño de la interfaz"), m(16.), th.tx, ANY);
    ui.label(x + w - 24., y + 92., &format!("{} %", 100 + size), n(15.), th.t2, ANY, Align::Right);
    track_bar(ui, rect(x + 24., y + 104., w - 48., 24.), (size + 20) as f32 / 60., Slide::Size, 5., true);
    y = next;
    let mut rows: Vec<Row> = vec![(LEAF, tr("Reducir animaciones"), Some((a.calm, Act::Calm)), None)];
    if app.season.xmas {
        rows.push((fiestas::TREE, tr("Adornos de Navidad"), Some((!a.xmas_off, Act::Xmas)), Some((tr("Ver"), Act::Carol))));
    }
    if app.season.new_year {
        rows.push((fiestas::BURST, tr("Año Nuevo"), Some((!a.new_year_off, Act::NewYear)), Some((tr("Ver"), Act::Toast))));
    }
    options(ui, x, y, w, rows, 0.)
}

fn sound(app: &App, ui: &mut U, x: f32, y: f32, w: f32) -> f32 {
    let th = ui.theme;
    let a = &app.account;
    let rows: Vec<Row> = vec![
        (WAVE, tr("Ondas con la música"), Some((!a.waves_off, Act::Waves)), None),
        (SOUND, tr("Sonido al abrir"), Some((!a.chime_off, Act::Chime)), None),
        (WORDS_ICON, tr("Letras"), Some((!a.words_off, Act::WordsOff)), None),
        (FADES, tr("Crossfade"), Some((!a.fade_off, Act::Fade)), None),
    ];
    // Lo que vale es lo de la cuenta de Spotify: si no coincide, se dice.
    let note = match crate::player::account_fade() {
        Some(s) if s > 0 && a.fade_off => Some(tr("Sigue encendido en tu cuenta. Apágalo en la app de Spotify: Ajustes, Reproducción, Crossfade.").to_owned()),
        Some(s) if s > 0 && s != a.fade => Some(tf!("Tu cuenta usa {} s. Se cambia en la app de Spotify: Ajustes, Reproducción, Crossfade.", s)),
        _ => None,
    };
    let top = y + 6. + rows.len() as f32 * ROW;
    let end = options(ui, x, y, w, rows, if note.is_some() { 66. } else { 36. });
    if let Some(note) = note {
        ui.write(x + 66., top + 36., &note, n(14.), th.t2, w - 88.);
    }
    ui.group(if a.fade_off { 0.4 } else { 1. }, (0., 0.), 1., (0., 0.), |ui| {
        track_bar(ui, rect(x + 66., top - 4., w - 152., 24.), f32::from(a.fade - 1) / 11., Slide::Fade, 5., true);
        ui.label(x + w - 22., top + 8., &tf!("{} s", a.fade), n(15.), th.t2, ANY, Align::Right);
    });
    end
}

/// Los ya armados.
fn presets() -> [(&'static str, [i8; 6]); 7] {
    [
        (tr("Plano"), [0; 6]),
        (tr("Graves"), [6, 5, 2, 0, 0, 0]),
        (tr("Agudos"), [0, 0, 0, 2, 4, 6]),
        (tr("Voces"), [-3, -1, 2, 4, 3, 0]),
        ("Rock", [5, 3, -1, 1, 3, 5]),
        (tr("Electrónica"), [5, 4, 0, -1, 3, 5]),
        (tr("Acústica"), [3, 2, 1, 1, 3, 2]),
    ]
}

fn equalizer(app: &App, ui: &mut U, x: f32, mut y: f32, w: f32) -> f32 {
    let a = &app.account;
    y = options(ui, x, y, w, vec![(EQ, tr("Ecualizador"), Some((a.eq, Act::Equal)), None)], 0.);
    y = ready_made(app, ui, x, y, w);
    let end = card(ui, x, y, w, 330.);
    sliders(app, ui, rect(x, y, w, 330.));
    end
}

/// Los sonidos ya armados, en renglones. Devuelve dónde va lo siguiente.
fn ready_made(app: &App, ui: &mut U, x: f32, mut y: f32, w: f32) -> f32 {
    let (a, g) = (&app.account, ui.theme.g);
    let mut at = x;
    for (name, bands) in presets() {
        let wide = ui.measure(name, m(15.)) + 32.;
        if at + wide > x + w {
            (at, y) = (x, y + 46.);
        }
        chip(ui, at, y, name, (a.eq && a.bands == bands).then_some(g), Act::Preset(bands));
        at += wide + 8.;
    }
    y + 54.
}

/// Botón que abre el ecualizador al lado de lo que suena. En verde si está puesto.
pub fn tuner(app: &App, ui: &mut U, x: f32, y: f32, size: f32) {
    let c = if app.account.eq { ui.theme.g } else { ui.theme.t2 };
    button(ui, x, y, size, EQ, size * 0.48, 1.7, c, None, Act::Tuner);
}

/// El ecualizador, abierto desde ese botón.
pub fn tuner_panel(app: &App, ui: &mut U) {
    let Some((since, from)) = app.tuner else { return };
    let th = ui.theme;
    ui.hit(id("fuera ecualizador"), rect(0., 0., ui.w, ui.h), Act::Tuner);
    let t = curve(OUT, ui.since(since, 0., 0.25));
    let (w, h) = (500f32.min(ui.w - 24.), 482.);
    let up = from.1 > ui.h / 2.;
    let x = (from.0 - w / 2.).clamp(12., (ui.w - w - 12.).max(12.));
    let y = if up { from.1 - h - 22. } else { from.1 + 22. };
    let r = rect(x, y.clamp(12., (ui.h - h - 12.).max(12.)), w, h);
    let slip = if up { 12. } else { -12. };
    ui.group(t, (0., (1. - t) * slip), mix(0.96, 1., t), from, |ui| {
        ui.float(r, 20., th.pop);
        ui.block(r);
        ui.write(r.x + 24., r.y + 35., tr("Ecualizador"), b(18.), th.tx, ANY);
        toggle(ui, r.right() - 68., r.y + 22., app.account.eq, Act::Equal);
        let low = ready_made(app, ui, r.x + 24., r.y + 64., w - 48.);
        sliders(app, ui, rect(r.x, low - 8., w, 330.));
    });
}

/// Las seis bandas, para arrastrar.
fn sliders(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let a = &app.account;
    let (x, y, w) = (r.x, r.y, r.w);
    let on = ui.ease(id("ecualizador puesto"), if a.eq { 1. } else { 0.4 }, 10.);
    ui.group(on, (0., 0.), 1., (0., 0.), |ui| {
        let field = rect(x + 58., y + 42., w - 82., 222.);
        let (top, room) = (field.y + EDGE, field.h - 2. * EDGE);
        let most = f32::from(BAND);
        for (k, text) in [(0., "+12"), (0.5, "0"), (1., "-12")] {
            let line = top + room * k;
            ui.fill(rect(field.x, line - 0.5, field.w, 1.), 0., fade(th.tx, if k == 0.5 { 0.16 } else { 0.07 }));
            ui.label(field.x - 12., line, text, n(13.), th.mu, ANY, Align::Right);
        }
        let each = field.w / 6.;
        let gains: Vec<f32> = (0..6).map(|i| ui.ease(id(("banda", i)), f32::from(a.bands[i]) / most, 14.)).collect();
        if crate::ecualizador::failed() {
            ui.label(field.x + field.w / 2., y + r.h - 22., tr("El sistema no me deja cambiar este sonido"), m(14.), th.t2, ANY, Align::Center);
        }
        // La forma del sonido, con las mismas barras finas que las ondas.
        let count = (field.w / 7.) as usize;
        let zero = top + room / 2.;
        for i in 0..count {
            let at = (i as f32 + 0.5) * 7.;
            let place = (at / each - 0.5).clamp(0., 5.);
            let (low, part) = ((place as usize).min(4), place - (place as usize).min(4) as f32);
            let gain = mix(gains[low], gains[low + 1], part * part * (3. - 2. * part));
            let tall = gain * room / 2.;
            let bar = rect(field.x + at - 1.5, zero - tall.max(0.) - 1.5, 3., tall.abs() + 3.);
            ui.fill(bar, 1.5, fade(th.g, 0.2 + 0.25 * gain.abs()));
        }
        for (i, gain) in gains.iter().enumerate() {
            let c = field.x + each * (i as f32 + 0.5);
            let slot = rect(c - each.min(80.) / 2., field.y, each.min(80.), field.h);
            let key = id(("barra de banda", i));
            let hot = ui.slider(key, slot, Slide::Band(i as u8));
            let k = ui.ease(key, f32::from(u8::from(hot)), 16.);
            ui.fill(rect(c - 2.5, top, 5., room), 2.5, th.tr);
            let knob = zero - gain * room / 2.;
            ui.fill(rect(c - 2.5, knob.min(zero), 5., (knob - zero).abs()), 2.5, th.g);
            let size = 9. + 2.5 * k;
            ui.fill(rect(c - size, knob - size, size * 2., size * 2.), size, th.g);
            ui.fill(rect(c - size + 4., knob - size + 4., size * 2. - 8., size * 2. - 8.), size - 4., th.on);
            let value = a.bands[i];
            let text = if value > 0 { format!("+{value} dB") } else { format!("{value} dB") };
            ui.label(c, y + 26., &text, m(14.), if value == 0 { th.mu } else { th.tx }, ANY, Align::Center);
            let tone = if crate::idioma::now() == "en" { TONES[i].replace(',', ".") } else { TONES[i].to_owned() };
            ui.label(c, field.bottom() + 26., &tone, n(14.), th.t2, ANY, Align::Center);
        }
    });
}

fn general(app: &App, ui: &mut U, x: f32, y: f32, w: f32, spot: &mut Option<Rect>) -> f32 {
    let th = ui.theme;
    let a = &app.account;
    let rows: Vec<Row> = vec![
        (PAD, tr("Modo juego"), Some((!a.game_off, Act::GameAuto)), Some((tr("Entrar"), Act::Game))),
        (WINDOW, tr("Mini reproductor"), None, Some((tr("Abrir"), Act::Mini))),
        (MOON, tr("Modo ambiente"), Some((!a.ambient_off, Act::AmbientAuto)), Some((tr("Ver"), Act::Ambient))),
        (crate::diario::BOOK, tr("Bitácora"), Some((!a.diary_off, Act::DiaryOff)), (!app.diary.is_empty()).then(|| (if app.diary_sure() { tr("¿Borrar todo?") } else { tr("Borrar") }, Act::DiaryClear))),
        (POWER, if cfg!(windows) { tr("Iniciar con Windows") } else { tr("Iniciar con el sistema") }, Some((app.startup, Act::Startup)), None),
    ];
    let line = y + 6. + rows.len() as f32 * ROW + ROW / 2.;
    let end = options(ui, x, y, w, rows, ROW);
    ui.icon(GLOBE, x + 36., line, 24., 1.7, th.tx);
    let name = tongue_name();
    let wide = ui.measure(name, m(15.)) + 54.;
    ui.write(x + 66., line, tr("Idioma"), m(16.), th.tx, w - wide - 100.);
    let r = rect(x + w - 22. - wide, line - 19., wide, 38.);
    let key = id("idiomas");
    let hot = ui.hit(key, r, Act::Tongues);
    let on = ui.ease(key, f32::from(u8::from(hot || app.tongues.is_some())), 16.);
    if th.glass { ui.card(r, 19., th.s2) } else { ui.fill(r, 19., th.s2) }
    ui.fill(r, 19., fade(th.ov, on));
    ui.write(r.x + 16., line, name, m(15.), th.tx, ANY);
    ui.icon(DOWN, r.right() - 22., line, 14., 2., th.t2);
    *spot = Some(r);
    end
}

fn about(app: &App, ui: &mut U, x: f32, mut y: f32, w: f32) -> f32 {
    let th = ui.theme;
    let a = &app.account;
    // La versión, y al lado lo que se puede hacer con ella.
    let end = card(ui, x, y, w, 100.);
    ui.logo(x + 52., y + 50., 52.);
    let (text, act) = if app.update.is_some() { (tr("Instalar"), Act::UpdateNow) } else { (tr("Cambios"), Act::Changes) };
    let wide = ui.measure(text, m(15.)) + 32.;
    let room = w - wide - 130.;
    let busy = !a.update_off && !app.update_note.is_empty();
    ui.write(x + 94., y + if busy { 39. } else { 50. }, &tf!("Tienes la versión {}", crate::actualizar::CURRENT), b(18.), th.tx, room);
    if busy {
        ui.write(x + 94., y + 63., &app.update_note, n(14.), if app.update.is_some() { th.g } else { th.mu }, room);
    }
    chip(ui, x + w - 22. - wide, y + 31., text, app.update.is_some().then_some(th.g), act);
    y = options(ui, x, end, w, vec![(RENEW, tr("Actualizar Fluify"), Some((!a.update_off, Act::UpdateAuto)), None)], 0.);
    let left = app.expires.map(hora::days_to).map(|d| tf!("El reproductor vence en {}.", days(d)));
    let end = card(ui, x, y, w, 110. + if left.is_some() { 24. } else { 0. });
    let mut at = x + 24.;
    at += pill(ui, at, y + 22., 42., tr("Reproductor"), None, false, Act::SetUp) + 8.;
    pill(ui, at, y + 22., 42., tr("Cerrar sesión"), None, false, Act::LogOut);
    for (i, text) in left.into_iter().chain([app.memory.clone()]).enumerate() {
        ui.write(x + 24., y + 84. + i as f32 * 24., &text, n(14.), th.mu, w - 48.);
    }
    ui.write(x, end + 6., tr("La música viene de Spotify."), n(14.), th.mu, w);
    end + 24.
}

fn tongue_name() -> &'static str {
    let now = crate::idioma::now();
    crate::idioma::all().find(|(code, _)| *code == now).map_or("Español", |(_, name)| name)
}

/// La lista de idiomas. Si algún día no entran todos, se desliza.
fn tongues(app: &App, ui: &mut U, spot: Rect) {
    let Some(since) = app.tongues else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(since, 0., 0.2));
    ui.hit(id("fuera idiomas"), rect(0., 0., ui.w, ui.h), Act::Tongues);
    let all: Vec<_> = crate::idioma::all().collect();
    let now = crate::idioma::now();
    let (step, w) = (40., 190.);
    let h = all.len().min(6) as f32 * step + 12.;
    let r = rect(spot.right() - w, (spot.bottom() + 6.).min(ui.h - h - 10.), w, h);
    ui.group(t, (0., (1. - t) * -8.), mix(0.96, 1., t), (spot.right(), r.y), |ui| {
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
