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

/// Un renglón. Los momentos van en milisegundos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub at: u64,
    pub end: u64,
    pub text: String,
    /// Cuándo se empieza a cantar cada parte, y en qué letra (en bytes) arranca.
    pub marks: Vec<(u64, usize)>,
}

impl Line {
    fn new(at: u64, text: impl Into<String>) -> Self {
        Self { at, text: text.into(), ..Self::default() }
    }

    /// Hasta qué letra se cantó, con decimales: la mitad de una palabra es la mitad de sus letras.
    fn sung(&self, ms: u64) -> f32 {
        let i = self.marks.partition_point(|m| m.0 <= ms);
        let Some(&(from, start)) = i.checked_sub(1).and_then(|i| self.marks.get(i)) else { return 0. };
        let (to, stop) = self.marks.get(i).copied().unwrap_or((self.end, self.text.len()));
        let part = if to > from { ((ms - from) as f32 / (to - from) as f32).min(1.) } else { 1. };
        start as f32 + (stop - start) as f32 * part
    }

    /// Hasta qué letra va la palabra que se está cantando.
    fn word(&self, ms: u64) -> usize {
        let i = self.marks.partition_point(|m| m.0 <= ms);
        if i == 0 { 0 } else { self.marks.get(i).map_or(self.text.len(), |m| m.1) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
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
        self.lines.partition_point(|l| l.at <= ms + EARLY).checked_sub(1)
    }

    /// Cuánto falta para el renglón que sigue.
    fn wait(&self, ms: u64) -> Option<u64> {
        let next = self.lines.get(self.lines.partition_point(|l| l.at <= ms + EARLY)).filter(|_| self.timed)?;
        Some(next.at - ms - EARLY)
    }

    /// Cuánto falta para la palabra que sigue en el renglón que se canta.
    fn wait_word(&self, ms: u64) -> Option<u64> {
        let line = &self.lines[self.current(ms)?];
        line.marks.iter().find(|m| m.0 > ms).map(|m| m.0 - ms)
    }
}

// ---------- LRCLIB ----------

/// Busca la letra, primero en la PC. `Err` si LRCLIB no contestó.
pub fn find(item: &Item, fade: u64) -> Result<Option<Lyrics>, ()> {
    let path = folder().join(crate::covers::name(&item.uri));
    let kept = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|k| k["uri"] == item.uri.as_str());
    // La 0.7.0 anotaba "no hay letra" de canciones que con crossfade le llegaban más cortas.
    let kept = kept.filter(|k| !k["letra"].is_null() || k["v"] == 2 || k["v"] == 3);
    // Antes de la 0.11.0 no se guardaba cuándo se canta cada palabra: esas se piden otra vez.
    let age = kept.as_ref().and_then(|k| if k["v"] == 3 { Some(hora::now() - k["cuando"].as_i64()?) } else { None });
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
    let short = found.as_ref().map(|v| json!({"instrumental": v["instrumental"], "syncedLyrics": v["syncedLyrics"], "plainLyrics": v["plainLyrics"], "lyricsfile": v["lyricsfile"]}));
    let _ = std::fs::create_dir_all(folder());
    let _ = crate::store::write(&path, json!({"v": 3, "uri": item.uri, "cuando": hora::now(), "letra": short}).to_string().as_bytes());
    Ok(found.as_ref().and_then(read))
}

fn ask(item: &Item, fade: u64) -> Result<Option<Value>, ()> {
    let (title, artist) = (plain_title(&item.name), first_artist(item));
    let site = base("FLUIFY_LETRAS", "https://lrclib.net");
    let song = format!("artist_name={}&track_name={}", encode(&artist), encode(&title));
    let exact = ask_json(&format!("{site}/api/get?{song}&album_name={}&duration={}", encode(&item.album), item.ms / 1000));
    if let Ok(Some(v)) = &exact
        && let Some(found) = read(v)
    {
        // Si no trae las palabras, otra carga de la misma grabación puede tenerlas.
        if found.timed && !by_word(v) {
            let all = ask_json(&format!("{site}/api/search?{song}")).ok().flatten();
            let all: Vec<Value> = all.as_ref().and_then(Value::as_array).into_iter().flatten().filter(|o| by_word(o) && read(o).is_some_and(|l| twin(&found, &l))).cloned().collect();
            if let Some(better) = pick(&all, &title, &artist, &[item.ms, item.ms + fade]) {
                return Ok(Some(better));
            }
        }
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
        let text = found.lines.into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n");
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
        // Con las palabras vale más, si la duración es prácticamente la misma.
        Some((found.instrumental, !found.timed, gap > 1.5, !by_word(v), (gap * 10.) as i64))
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
    let mut lines = v["lyricsfile"].as_str().map(filed).unwrap_or_default();
    if !lines.iter().any(|l| !l.marks.is_empty()) {
        lines = timed(v["syncedLyrics"].as_str().unwrap_or_default());
    }
    if lines.iter().any(|l| !l.text.is_empty()) {
        pace(&mut lines);
        return Some(Lyrics { lines, timed: true, instrumental: false });
    }
    let plain = v["plainLyrics"].as_str().map(str::trim).filter(|t| !t.is_empty())?;
    Some(Lyrics { lines: plain.lines().map(|l| Line::new(0, l.trim())).collect(), ..Lyrics::default() })
}

/// Trae el momento de cada palabra.
fn by_word(v: &Value) -> bool {
    v["hasWordSync"] == true
}

/// Las dos cargas son de la misma grabación: los renglones caen en el mismo momento.
fn twin(a: &Lyrics, b: &Lyrics) -> bool {
    let sung = |l: &Lyrics| l.lines.iter().filter(|l| !l.text.is_empty()).map(|l| (fold(&l.text), l.at)).collect::<Vec<_>>();
    let (a, b) = (sung(a), sung(b));
    let mut gaps: Vec<u64> = a.iter().filter_map(|(text, at)| b.iter().filter(|o| o.0 == *text).map(|o| o.1.abs_diff(*at)).min()).collect();
    gaps.sort_unstable();
    gaps.len() * 2 >= a.len().min(b.len()) && gaps.get(gaps.len() / 2).is_some_and(|gap| *gap < 700)
}

/// Lee el formato propio de LRCLIB, un YAML con el momento de cada renglón y de cada palabra.
fn filed(text: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    // Las partes del renglón que se está leyendo: cuándo empieza cada una y qué dice.
    let mut parts: Vec<(u64, String)> = Vec::new();
    let mut base = None;
    let mut in_word = false;
    fn close(lines: &mut [Line], parts: &mut Vec<(u64, String)>) {
        let Some(line) = lines.last_mut() else { return };
        line.text = line.text.trim().to_owned();
        let mut from = 0;
        for (at, part) in parts.drain(..) {
            let part = part.trim();
            // Si las partes no arman el renglón, no sirven.
            let Some(found) = line.text[from..].find(part) else { return line.marks.clear() };
            if !part.is_empty() {
                line.marks.push((at, from + found));
            }
            from += found + part.len();
        }
    }
    for raw in text.lines().skip_while(|l| l.trim_end() != "lines:").skip(1) {
        let mut row = raw.trim_start();
        let mut deep = raw.len() - row.len();
        if let Some(rest) = row.strip_prefix("- ") {
            let base = *base.get_or_insert(deep);
            in_word = deep > base;
            if in_word {
                parts.push((0, String::new()));
            } else {
                close(&mut lines, &mut parts);
                lines.push(Line::default());
            }
            deep += 2;
            row = rest.trim_start();
        } else if deep == 0 {
            break;
        } else if base.is_some_and(|b| deep <= b + 2) {
            in_word = false;
        }
        let _ = deep;
        let (Some((key, value)), Some(line)) = (row.split_once(':'), lines.last_mut()) else { continue };
        match (key, in_word) {
            ("text", false) => line.text = scalar(value),
            ("start_ms", false) => line.at = value.trim().parse().unwrap_or(line.at),
            ("end_ms", false) => line.end = value.trim().parse().unwrap_or(0),
            ("text", true) => parts.last_mut().unwrap().1 = scalar(value),
            ("start_ms", true) => parts.last_mut().unwrap().0 = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }
    close(&mut lines, &mut parts);
    lines.sort_by_key(|l| l.at);
    lines
}

/// Un texto de YAML de un solo renglón, con comillas o sin ellas.
fn scalar(value: &str) -> String {
    let value = value.trim();
    if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    if value.len() > 1 && value.starts_with('"') {
        return serde_json::from_str(value).unwrap_or_else(|_| value.trim_matches('"').to_owned());
    }
    value.to_owned()
}

/// Lo que se tarda en cantar una letra, cuando hay que calcularlo.
const LETTER: u64 = 120;

/// Completa cuándo termina cada renglón y, si no se sabe, reparte el tiempo entre sus palabras.
fn pace(lines: &mut [Line]) {
    for i in 0..lines.len() {
        let next = lines.get(i + 1).map_or(u64::MAX, |l| l.at);
        let line = &mut lines[i];
        let letters = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count() as u64;
        // En los idiomas sin espacios cada signo lleva más que una letra.
        let each = if line.text.chars().any(|c| ('\u{3040}'..'\u{e000}').contains(&c)) { LETTER * 2 } else { LETTER };
        let natural = letters(&line.text) * each + 350;
        if line.end <= line.at || line.end > next {
            let last = line.marks.last().copied();
            let (from, long) = last.map_or((line.at, natural), |(at, start)| (at, letters(&line.text[start..]) * each + 250));
            line.end = (from + long).min(next.max(from + 1));
        }
        if line.marks.is_empty() && !line.text.is_empty() {
            let room = line.end - line.at;
            let all = letters(&line.text).max(1);
            let starts = line.text.char_indices().scan(' ', |before, (i, c)| Some((i, std::mem::replace(before, c), c)));
            let starts: Vec<usize> = starts.filter(|(_, before, c)| before.is_whitespace() && !c.is_whitespace()).map(|s| s.0).collect();
            line.marks = starts.into_iter().map(|s| (line.at + room * letters(&line.text[..s]) / all, s)).collect();
        }
    }
}

/// Lee "[01:23.45] texto". Un renglón puede repetirse en varios momentos, y algunos traen también
/// el de cada palabra: "<01:23.45> una <01:24.00> palabra".
fn timed(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let (mut rest, mut times) = (line.trim(), Vec::new());
        while let Some((stamp, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(ms) = moment(stamp) else { break };
            times.push(ms);
            rest = after.trim_start();
        }
        let first = times.first().copied().unwrap_or(0);
        let whole = words(rest.trim());
        // Si el renglón se repite, sus palabras se corren con él.
        lines.extend(times.into_iter().map(|at| {
            let marks = whole.marks.iter().map(|m| ((m.0 + at).saturating_sub(first), m.1)).collect();
            Line { at, end: 0, text: whole.text.clone(), marks }
        }));
    }
    lines.sort_by_key(|l| l.at);
    lines
}

fn words(rest: &str) -> Line {
    let mut line = Line::default();
    for (i, piece) in rest.split('<').enumerate() {
        match piece.split_once('>').and_then(|(stamp, after)| Some((moment(stamp)?, after))).filter(|_| i > 0) {
            Some((ms, after)) => {
                let after = if line.text.is_empty() || line.text.ends_with(' ') { after.trim_start() } else { after };
                let gap = after.len() - after.trim_start().len();
                if !after.trim().is_empty() {
                    line.marks.push((ms, line.text.len() + gap));
                }
                line.text += after;
            }
            None => {
                if i > 0 {
                    line.text.push('<');
                }
                line.text += piece;
            }
        }
    }
    line.text.truncate(line.text.trim_end().len());
    line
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
            let at = self.now.position_ms();
            let word = l.wait_word(at).filter(|_| self.account.calm).unwrap_or(u64::MAX);
            return l.wait(at).or(Some(u64::MAX)).filter(|_| self.now.playing).map_or(far, |line| Duration::from_millis(line.min(word)).min(far));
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
        for (i, line) in lyrics.lines.iter().enumerate() {
            let (ms, text) = (&line.at, &line.text);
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
                let singing = here == Some(i) && !text.is_empty();
                let c = blend(fade(th.mu, 0.75), if lyrics.timed { th.tx } else { th.t2 }, if singing { on * 0.12 } else { on });
                // La parte ya cantada, en letras. Con menos animaciones avanza de a una palabra.
                let now = app.now.position_ms();
                let sung = if !singing { 0. } else if app.account.calm { line.word(now) as f32 } else { line.sung(now) };
                if singing && app.now.playing && !app.account.calm && now < line.end {
                    (ui.idle, ui.quick) = (true, true);
                }
                let mut from = 0;
                for (k, l) in rows.iter().enumerate() {
                    let middle = y + 7. + step * (k as f32 + 0.5);
                    // Arriba y abajo se desvanece en vez de cortarse. Arriba de todo no hace falta.
                    let top = if at < 1. { 1. } else { ((middle - area.y - 8.) / 34.).clamp(0., 1.) };
                    let low = ((area.bottom() - 8. - middle) / 60.).clamp(0., 1.);
                    let edge = top.min(low);
                    ui.write(area.x, middle, l, st, fade(c, c[3] * edge), ANY);
                    if singing {
                        from += text[from..].find(l.as_str()).unwrap_or(0);
                        let done = sung - from as f32;
                        from = (from + l.len()).min(text.len());
                        if done > 0. {
                            let wide = reach(ui, l, st, done);
                            let part = rect(area.x - 2., middle - step * 0.62, wide + 2., step * 1.24);
                            ui.clipped(part, 0., |ui| {
                                ui.write(area.x, middle, l, st, fade(th.g, edge), ANY);
                            });
                        }
                    }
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

/// Dónde termina la parte cantada de un renglón, si se cantaron `done` bytes.
fn reach(ui: &mut U, row: &str, st: crate::text::Style, done: f32) -> f32 {
    let whole = ui.measure(row, st);
    if done >= row.len() as f32 {
        return whole + 4.;
    }
    let mut cuts = row.char_indices().map(|c| c.0).chain([row.len()]);
    let low = cuts.clone().take_while(|c| *c as f32 <= done).last().unwrap_or(0);
    let high = cuts.find(|c| *c > low).unwrap_or(row.len());
    let (a, z) = (ui.measure(&row[..low], st), ui.measure(&row[..high], st));
    mix(a, z, (done - low as f32) / (high - low).max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_tiempos() {
        let l = timed("[ar:Ana]\n[00:12.50] uno\n[01:02.00][00:20] dos\n[00:15.00]\nsuelto\n[00:99.00] mal");
        assert_eq!(l, [Line::new(12_500, "uno"), Line::new(15_000, ""), Line::new(20_000, "dos"), Line::new(62_000, "dos")]);
        let l = Lyrics { lines: l, timed: true, instrumental: false };
        assert_eq!([l.current(0), l.current(12_500), l.current(19_000), l.current(90_000)], [None, Some(0), Some(1), Some(3)]);
        assert_eq!((l.wait(12_000), l.wait(90_000)), (Some(350), None));
    }

    #[test]
    fn sigue_palabra_por_palabra() {
        let file = "version: '1.0'\nmetadata:\n  title: 'lines:'\nlines:\n- text: Brave shine, it''s\n  start_ms: 1000\n  end_ms: 2000\n  words:\n  - text: 'Brave '\n    start_ms: 1000\n  - text: \"shine, \"\n    start_ms: 1400\n  - text: it''s\n    start_ms: 1800\n- text: ''\n  start_ms: 2100\nplain: |-\n  - text: no";
        let l = filed(file);
        assert_eq!((l.len(), l[0].at, l[0].end, &l[0].marks[..]), (2, 1000, 2000, &[(1000, 0), (1400, 6), (1800, 13)][..]));
        assert_eq!([l[0].sung(900), l[0].sung(1200), l[0].sung(1400), l[0].sung(9000)], [0., 3., 6., l[0].text.len() as f32]);
        assert_eq!([l[0].word(900), l[0].word(1000), l[0].word(1900)], [0, 6, l[0].text.len()]);
        // Con otra sangría, los momentos después de las palabras, y sin palabras.
        let l = filed("lines:\n  - text: \"a \\\"b\\\"\"\n    words: []\n    start_ms: 5\n    end_ms: 9\n");
        assert_eq!(l, [Line { at: 5, end: 9, text: "a \"b\"".into(), marks: vec![] }]);
        // Palabras que no arman el renglón no valen.
        assert!(filed("lines:\n- text: uno dos\n  words:\n  - text: tres\n    start_ms: 4\n")[0].marks.is_empty());
        let l = timed("[00:01.00] <00:01.00> uno <00:01.50> dos\n[00:05.00] a < b");
        assert_eq!((l[0].text.as_str(), &l[0].marks[..], l[1].text.as_str()), ("uno dos", &[(1000, 0), (1500, 4)][..], "a < b"));
    }

    #[test]
    fn sin_palabras_reparte_el_tiempo() {
        let mut l = timed("[00:01.00] uno cuatro\n[00:01.90] sí\n[00:30.00] fin");
        pace(&mut l);
        assert_eq!((l[0].end, &l[0].marks[..]), (1900, &[(1000, 0), (1300, 4)][..]));
        // Un silencio largo no estira la última palabra.
        assert_eq!(l[1].end, 1900 + 2 * LETTER + 350);
        let whole = Lyrics { lines: l, timed: true, instrumental: false };
        assert_eq!((whole.wait_word(1100), whole.wait_word(1500)), (Some(200), None));
    }

    /// Con letras de verdad bajadas de LRCLIB: `LETRAS=carpeta cargo test letras_de_verdad`.
    #[test]
    fn letras_de_verdad() {
        let Ok(folder) = std::env::var("LETRAS") else { return };
        let (mut good, mut all) = (0, 0);
        for file in std::fs::read_dir(folder).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
            let v: Value = serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
            for v in v.as_array().unwrap().iter().filter(|v| by_word(v)) {
                for l in filed(v["lyricsfile"].as_str().unwrap()).iter().filter(|l| !l.text.is_empty()) {
                    (all, good) = (all + 1, good + usize::from(!l.marks.is_empty() && l.marks.is_sorted()));
                }
                read(v).unwrap();
            }
        }
        println!("{good} de {all} renglones con palabras");
        assert!(good * 100 > all * 90);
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
        assert_eq!(read(&found), Some(Lyrics { lines: vec![Line::new(0, "a"), Line::new(0, "b")], ..Lyrics::default() }));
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
