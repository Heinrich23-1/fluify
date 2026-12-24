//! La letra de lo que suena. Spotify no se la pasa a otras apps, así que sale de LRCLIB, una
//! base abierta. Solo se manda título, artista, álbum y duración, y solo con la letra a la vista.

use crate::api::{ask_json, base, encode};
use crate::app::{Act, App, post};
use crate::hora;
use crate::idioma::tr;
use crate::player::Item;
use crate::ui::*;
use crate::view::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const WORDS: u64 = 0x1e72a;
const DAY: i64 = 86_400;
/// Una grabación que dura más o menos que esto es otra.
const DRIFT: f64 = 6.;
/// Después de mover la letra a mano, cuánto se espera para volver a seguir la canción.
const HANDS: Duration = Duration::from_secs(4);
/// Lo que tarda en verse el cambio de renglón.
const EARLY: u64 = 150;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// Cuándo empieza cada renglón, en milisegundos, y qué dice.
    pub lines: Vec<(u64, String)>,
    /// Los tiempos son de verdad.
    pub timed: bool,
    pub instrumental: bool,
}

pub enum State {
    Asking,
    Found(Lyrics),
    None,
    /// LRCLIB no contestó, y cuándo se le preguntó.
    Failed(Instant),
}

pub struct Words {
    pub uri: String,
    pub state: State,
}

impl Lyrics {
    /// El renglón que se canta en ese momento.
    fn current(&self, ms: u64) -> Option<usize> {
        if !self.timed {
            return None;
        }
        self.lines.partition_point(|l| l.0 <= ms + EARLY).checked_sub(1)
    }

    /// Cuánto falta para el renglón que sigue.
    fn wait(&self, ms: u64) -> Option<u64> {
        let next = self.lines.get(self.lines.partition_point(|l| l.0 <= ms + EARLY)).filter(|_| self.timed)?;
        Some(next.0 - ms - EARLY)
    }
}

// ---------- LRCLIB ----------

/// Busca la letra, primero en la PC. `Err` si LRCLIB no contestó.
pub fn find(item: &Item, fade: u64) -> Result<Option<Lyrics>, ()> {
    let path = folder().join(crate::covers::name(&item.uri));
    let kept = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|k| k["uri"] == item.uri.as_str());
    // La 0.7.0 anotaba "no hay letra" de canciones que con crossfade le llegaban más cortas.
    let kept = kept.filter(|k| !k["letra"].is_null() || k["v"] == 2);
    let age = kept.as_ref().and_then(|k| Some(hora::now() - k["cuando"].as_i64()?));
    let kept = kept.map(|mut k| k["letra"].take());
    if let (Some(v), Some(age)) = (&kept, age) {
        // Que no haya letra puede cambiar: esa respuesta sirve menos.
        if (0..if v.is_null() { DAY } else { 30 * DAY }).contains(&age) {
            return Ok(read(v));
        }
    }
    let Ok(found) = ask(item, fade) else {
        // Sin conexión sirve una vieja.
        return kept.as_ref().and_then(read).map(Some).ok_or(());
    };
    let short = found.as_ref().map(|v| json!({"instrumental": v["instrumental"], "syncedLyrics": v["syncedLyrics"], "plainLyrics": v["plainLyrics"]}));
    let _ = std::fs::create_dir_all(folder());
    let _ = crate::store::write(&path, json!({"v": 2, "uri": item.uri, "cuando": hora::now(), "letra": short}).to_string().as_bytes());
    Ok(found.as_ref().and_then(read))
}

fn ask(item: &Item, fade: u64) -> Result<Option<Value>, ()> {
    let (title, artist) = (plain_title(&item.name), first_artist(item));
    let site = base("FLUIFY_LETRAS", "https://lrclib.net");
    let song = format!("artist_name={}&track_name={}", encode(&artist), encode(&title));
    let exact = ask_json(&format!("{site}/api/get?{song}&album_name={}&duration={}", encode(&item.album), item.ms / 1000));
    if let Ok(Some(v)) = &exact
        && read(v).is_some()
    {
        return Ok(Some(v.clone()));
    }
    // El mismo tema puede estar cargado con otro disco.
    let all = ask_json(&format!("{site}/api/search?{song}"))?;
    let best = all.as_ref().and_then(Value::as_array).and_then(|all| pick(all, &title, &artist, &[item.ms, item.ms + fade]));
    if best.is_some() {
        return Ok(best);
    }
    // Ninguna dura lo mismo, o el título trae un agregado. Con el título pelado y sin tiempos,
    // la letra de otra grabación también sirve.
    let bare = bare_title(&title);
    let all = ask_json(&format!("{site}/api/search?artist_name={}&track_name={}", encode(&artist), encode(&bare)))?;
    match (all.as_ref().and_then(Value::as_array).and_then(|all| other(all, &bare, &artist)), exact) {
        (None, Err(())) => Err(()),
        (best, _) => Ok(best),
    }
}

/// La letra de otra grabación del mismo tema, sin sus tiempos.
fn other(all: &[Value], bare: &str, artist: &str) -> Option<Value> {
    let words = |v: &Value| {
        let same = fold(&bare_title(v["trackName"].as_str()?)) == fold(bare) && fold(v["artistName"].as_str()?).contains(&fold(artist));
        let found = read(v).filter(|l| same && !l.instrumental)?;
        let text = found.lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join("\n");
        Some(json!({"instrumental": false, "syncedLyrics": null, "plainLyrics": text}))
    };
    all.iter().find_map(words)
}

/// La que más se parece: mismo título y artista, casi la misma duración, y mejor con tiempos.
fn pick(all: &[Value], title: &str, artist: &str, lengths: &[u64]) -> Option<Value> {
    let same = |v: &Value, to: &str| v.as_str().is_some_and(|s| fold(&plain_title(s)) == fold(to));
    let near = |v: &Value| {
        let singer = fold(v["artistName"].as_str().unwrap_or_default());
        let long = v["duration"].as_f64()?;
        let gap = lengths.iter().map(|ms| (long - *ms as f64 / 1000.).abs()).fold(f64::MAX, f64::min);
        let fits = same(&v["trackName"], title) && singer.contains(&fold(artist)) && gap <= DRIFT;
        let found = read(v).filter(|_| fits)?;
        Some((found.instrumental, !found.timed, (gap * 10.) as i64))
    };
    all.iter().filter_map(|v| Some((near(v)?, v))).min_by_key(|(k, _)| *k).map(|(_, v)| v.clone())
}

/// Ya se sabe todo lo que hace falta para buscarla.
fn told(item: &Item) -> bool {
    !item.name.is_empty() && !first_artist(item).is_empty() && item.ms > 0
}

fn first_artist(item: &Item) -> String {
    match &item.artist {
        Some((_, name)) => name.clone(),
        None => item.artists.split(", ").next().unwrap_or_default().trim().to_owned(),
    }
}

/// Minúsculas, solo letras y números, sin los acentos más comunes.
fn fold(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(|c| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    }).collect()
}

/// El título sin lo que Spotify le agrega: "(feat. …)", "- Remastered 2011".
fn plain_title(title: &str) -> String {
    const EXTRA: [&str; 15] = ["feat", "ft", "featuring", "with", "con", "remaster", "remastered", "remasterizado", "version", "versión", "edit", "mono", "stereo", "bonus", "deluxe"];
    let extra = |part: &str| part.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| EXTRA.contains(&w));
    let mut text = title.trim().to_owned();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = text[from..].find(open).map(|a| a + from) {
            let Some(b) = text[a..].find(close).map(|b| b + a) else { break };
            if a > 0 && extra(&text[a..b]) {
                text.replace_range(a..=b, "");
            } else {
                from = b + 1;
            }
        }
    }
    if let Some(at) = text.rfind(" - ").filter(|at| extra(&text[*at..])) {
        text.truncate(at);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El título sin nada de lo que va entre paréntesis o después de un guion.
fn bare_title(title: &str) -> String {
    let title = title.split(" - ").next().unwrap_or(title);
    let end = title.char_indices().find(|(i, c)| *i > 0 && matches!(c, '(' | '[')).map_or(title.len(), |(i, _)| i);
    title[..end].trim().to_owned()
}

fn read(v: &Value) -> Option<Lyrics> {
    if v["instrumental"] == true {
        return Some(Lyrics { instrumental: true, ..Lyrics::default() });
    }
    let timed = timed(v["syncedLyrics"].as_str().unwrap_or_default());
    if timed.iter().any(|l| !l.1.is_empty()) {
        return Some(Lyrics { lines: timed, timed: true, instrumental: false });
    }
    let plain = v["plainLyrics"].as_str().map(str::trim).filter(|t| !t.is_empty())?;
    Some(Lyrics { lines: plain.lines().map(|l| (0, l.trim().to_owned())).collect(), ..Lyrics::default() })
}

/// Lee "[01:23.45] texto". Un renglón puede repetirse en varios momentos.
fn timed(text: &str) -> Vec<(u64, String)> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let (mut rest, mut times) = (line.trim(), Vec::new());
        while let Some((stamp, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(ms) = moment(stamp) else { break };
            times.push(ms);
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|ms| (ms, rest.trim().to_owned())));
    }
    lines.sort_by_key(|l| l.0);
    lines
}

fn moment(stamp: &str) -> Option<u64> {
    let (minutes, seconds) = stamp.split_once(':')?;
    let seconds: f64 = seconds.parse().ok().filter(|s| (0. ..60.).contains(s))?;
    Some(u64::from(minutes.parse::<u32>().ok()?) * 60_000 + (seconds * 1000.).round() as u64)
}

fn folder() -> PathBuf {
    crate::store::bulky_dir().join("letras")
}

pub fn forget() {
    let _ = std::fs::remove_dir_all(folder());
}

/// Borra las que hace mucho que no se usan.
pub fn tidy() {
    for entry in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
        if age.is_some_and(|age| age.as_secs() as i64 > 60 * DAY) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

// ---------- En la portada grande ----------

impl App {
    fn words_seen(&self) -> bool {
        self.big.as_ref().is_some_and(|b| b.closing.is_none()) && self.account.words && !self.account.words_off
    }

    /// Pide la letra si está a la vista. Devuelve cuánto falta para el próximo renglón.
    pub fn follow_words(&mut self) -> Duration {
        let far = Duration::from_secs(60);
        let Some(item) = self.now.item.as_ref().filter(|_| self.words_seen()) else { return far };
        let known = self.words.as_ref().is_some_and(|w| w.uri == item.uri && !matches!(w.state, State::Failed(at) if at.elapsed() > Duration::from_secs(30)));
        if known {
            let Some(Words { state: State::Found(l), .. }) = &self.words else { return far };
            return l.wait(self.now.position_ms()).filter(|_| self.now.playing).map_or(far, Duration::from_millis);
        }
        // Al cambiar de canción el reproductor avisa primero cuál es, y un momento después cómo
        // se llama, de quién es y cuánto dura. Buscar antes daría que no hay letra.
        if item.uri.starts_with("spotify:") && !told(item) {
            self.words = None;
            return far;
        }
        let item = item.clone();
        let fade = self.account.fading().map_or(0, |s| (s * 1000.) as u64);
        self.words = Some(Words { uri: item.uri.clone(), state: State::Asking });
        std::thread::spawn(move || {
            let found = find(&item, fade);
            post(move |app| {
                // Mientras llegaba pudo cambiar la canción.
                if let Some(w) = app.words.as_mut().filter(|w| w.uri == item.uri) {
                    w.state = match found {
                        Ok(Some(lyrics)) => State::Found(lyrics),
                        Ok(None) => State::None,
                        Err(()) => State::Failed(Instant::now()),
                    };
                }
            });
        });
        far
    }
}

pub fn draw(app: &App, ui: &mut U, area: Rect) {
    let th = ui.theme;
    let note = |ui: &mut U, text: &str| {
        for (i, l) in ui.wrap(text, n(17.), area.w, 3).iter().enumerate() {
            ui.write(area.x, area.y + 18. + i as f32 * 26., l, n(17.), th.mu, ANY);
        }
    };
    let Some(item) = &app.now.item else { return note(ui, tr("Pon algo a sonar para ver su letra.")) };
    let lyrics = match app.words.as_ref().filter(|w| w.uri == item.uri).map(|w| &w.state) {
        None | Some(State::Asking) => return note(ui, tr("Buscando la letra…")),
        Some(State::None) => return note(ui, tr("No encontré la letra de esta canción.")),
        Some(State::Failed(_)) => return note(ui, tr("No pude conectarme con LRCLIB. Lo intento de nuevo en un rato.")),
        Some(State::Found(l)) if l.instrumental => return note(ui, tr("Es instrumental: no tiene letra.")),
        Some(State::Found(l)) => l,
    };
    let key = WORDS ^ id(item.uri.as_str());
    let here = lyrics.current(app.now.position_ms());
    let st = if lyrics.timed { b(25.) } else { m(19.) };
    let step = st.size * 1.3;
    // Lugar de sobra abajo para que el último renglón también pueda subir.
    let lead = if lyrics.timed { area.h * 0.3 } else { 0. };
    let mut goal = 0.;
    ui.scroll(key, area, |ui, at| {
        let mut y = area.y - at + 4.;
        for (i, (ms, text)) in lyrics.lines.iter().enumerate() {
            let words = if text.is_empty() { if lyrics.timed { "♪" } else { "" } } else { text };
            let rows = ui.wrap(words, st, area.w - 24., 6);
            let r = rect(area.x - 12., y, area.w, rows.len().max(1) as f32 * step + if lyrics.timed { 14. } else { 0. });
            if here == Some(i) {
                goal = (y + at - area.y - lead).max(0.);
            }
            if ui.visible(r) {
                let row = id(("renglón", i));
                let hot = lyrics.timed && ui.hit(row, r, Act::SeekTo(*ms));
                let on = ui.ease(row, if !lyrics.timed || here == Some(i) { 1. } else if hot { 0.35 } else { 0. }, 9.);
                let c = blend(fade(th.mu, 0.75), if lyrics.timed { th.tx } else { th.t2 }, on);
                for (k, l) in rows.iter().enumerate() {
                    let middle = y + 7. + step * (k as f32 + 0.5);
                    // Arriba y abajo se desvanece en vez de cortarse. Arriba de todo no hace falta.
                    let top = if at < 1. { 1. } else { ((middle - area.y - 8.) / 34.).clamp(0., 1.) };
                    let low = ((area.bottom() - 8. - middle) / 60.).clamp(0., 1.);
                    ui.write(area.x, middle, l, st, fade(c, c[3] * top.min(low)), ANY);
                }
            }
            y += r.h;
        }
        ui.write(area.x, y + 26., tr("Letra de LRCLIB"), n(13.), th.mu, area.w);
        y + 50. + if lyrics.timed { area.h * 0.4 } else { 0. } - (area.y - at)
    });
    if here.is_some() && !ui.handled(key, HANDS) {
        ui.scroll_to(key, goal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_tiempos() {
        let l = timed("[ar:Ana]\n[00:12.50] uno\n[01:02.00][00:20] dos\n[00:15.00]\nsuelto\n[00:99.00] mal");
        assert_eq!(l, [(12_500, "uno".to_owned()), (15_000, String::new()), (20_000, "dos".into()), (62_000, "dos".into())]);
        let l = Lyrics { lines: l, timed: true, instrumental: false };
        assert_eq!([l.current(0), l.current(12_500), l.current(19_000), l.current(90_000)], [None, Some(0), Some(1), Some(3)]);
        assert_eq!((l.wait(12_000), l.wait(90_000)), (Some(350), None));
    }

    #[test]
    fn limpia_el_titulo() {
        for (from, to) in [("Marea (feat. Ana)", "Marea"), ("Marea - Remastered 2011", "Marea"), ("Marea - En vivo", "Marea - En vivo"),
            ("(Casi) Marea [Deluxe Version]", "(Casi) Marea"), ("Marea (parte 2)", "Marea (parte 2)"), ("Sin (cerrar", "Sin (cerrar")] {
            assert_eq!(plain_title(from), to);
        }
    }

    #[test]
    fn elige_la_grabacion_correcta() {
        let song = |name: &str, singer: &str, long: f64, synced: &str| json!({"trackName": name, "artistName": singer, "duration": long, "syncedLyrics": synced, "plainLyrics": "a"});
        let all = [song("Marea", "Otro", 200., ""), song("Marea", "Ana", 290., "[00:01.00] a"), song("marea", "Ana", 200., ""), song("Maréa", "Ana & Leo", 203., "[00:01.00] b")];
        assert_eq!(pick(&all, "Marea", "Ana", &[200_000]).unwrap()["duration"], 203.);
        assert_eq!(pick(&all[..3], "Marea", "Ana", &[200_000]).unwrap()["duration"], 200.);
        assert!(pick(&all[..2], "Marea", "Ana", &[200_000]).is_none());
        // Con doce segundos de crossfade, el reproductor la informa más corta.
        assert_eq!(pick(&all, "Marea", "Ana", &[191_000, 203_000]).unwrap()["duration"], 203.);
    }

    #[test]
    fn otra_grabacion_va_sin_tiempos() {
        assert_eq!(["Marea - Live at Río", "Marea (parte 2)", "(Casi) Marea", "Marea - Radio Edit"].map(bare_title), ["Marea", "Marea", "(Casi) Marea", "Marea"]);
        let song = |name: &str, singer: &str| json!({"trackName": name, "artistName": singer, "duration": 90., "syncedLyrics": "[00:01.00] a\n[00:02.00] b"});
        let found = other(&[song("Marea", "Otro"), song("Marea (Live)", "Ana")], "Marea", "Ana").unwrap();
        assert_eq!(read(&found), Some(Lyrics { lines: vec![(0, "a".into()), (0, "b".into())], ..Lyrics::default() }));
        assert!(other(&[song("Marejada", "Ana")], "Marea", "Ana").is_none());
        assert!(other(&[json!({"trackName": "Marea", "artistName": "Ana", "instrumental": true})], "Marea", "Ana").is_none());
    }

    #[test]
    fn espera_a_saber_que_cancion_es() {
        let mut item = Item { uri: "spotify:track:a".into(), name: "Marea".into(), ms: 1, ..Item::default() };
        assert!(!told(&item));
        item.artists = "Ana, Leo".into();
        assert!(told(&item));
        assert!(!told(&Item { ms: 0, ..item }));
    }

    #[test]
    fn sin_letra_no_inventa() {
        assert_eq!(read(&json!({"syncedLyrics": null, "plainLyrics": " "})), None);
        assert!(read(&json!({"instrumental": true})).unwrap().instrumental);
        assert!(!read(&json!({"plainLyrics": "a\nb"})).unwrap().timed);
    }
}
