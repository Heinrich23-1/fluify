//! Bitácora: cuánto se escucha en Fluify, día por día. Se anota y se guarda solo en esta PC.

use crate::api::Track;
use crate::hora;
use crate::ultimo::{track_from, track_json};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Segundos que tiene que sonar una canción para contar como escuchada, o la mitad si es corta.
const ENOUGH: f32 = 30.;
/// Segundos de música para que un día cuente en la racha.
const COUNTS: u32 = 60;
/// Cada cuánto se guarda mientras suena.
const SAVE: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, Default, PartialEq)]
struct Day {
    /// Segundos en cada hora.
    hours: [u32; 24],
    /// Número de canción, veces y segundos.
    songs: Vec<(usize, u32, u32)>,
}

/// La canción que se está escuchando, hasta que cambie.
#[derive(Debug, Default)]
struct Run {
    uri: String,
    heard: f32,
    counted: bool,
    /// Por dónde iba, para notar si empezó otra vez.
    at: u64,
}

#[derive(Debug, Default)]
pub struct Diary {
    songs: Vec<Track>,
    known: HashMap<String, usize>,
    /// Los días se cuentan desde 1970, con la hora de esta PC.
    days: BTreeMap<i64, Day>,
    run: Run,
    /// Fracción de segundo que falta anotar.
    rest: f32,
    tick: Option<Instant>,
    saved: Option<Instant>,
    changed: bool,
}

/// Algo muy escuchado: qué, cuántas veces y cuántos segundos.
#[derive(Clone, Debug, PartialEq)]
pub struct Loved<T> {
    pub what: T,
    pub times: u32,
    pub seconds: u32,
}

fn file() -> PathBuf {
    crate::store::data_dir().join("bitacora.json")
}

impl Diary {
    pub fn load() -> Self {
        std::fs::read(file()).ok().and_then(|b| Self::parse(&b)).unwrap_or_default()
    }

    pub fn forget() {
        let _ = std::fs::remove_file(file());
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        let songs: Vec<Track> = v["canciones"].as_array()?.iter().map(track_from).collect();
        let known = songs.iter().enumerate().map(|(i, t)| (t.uri.clone(), i)).collect();
        let number = |v: &Value| v.as_u64().unwrap_or(0) as u32;
        let mut days = BTreeMap::new();
        for (day, d) in v["dias"].as_object()? {
            let of_day = d["canciones"].as_array()?.iter().map(|s| (number(&s[0]) as usize, number(&s[1]), number(&s[2])));
            let day_songs = of_day.filter(|s| s.0 < songs.len()).collect();
            days.insert(day.parse().ok()?, Day { hours: std::array::from_fn(|h| number(&d["horas"][h])), songs: day_songs });
        }
        Some(Self { songs, known, days, ..Self::default() })
    }

    fn encode(&self) -> Vec<u8> {
        let days: serde_json::Map<String, Value> =
            self.days.iter().map(|(day, d)| (day.to_string(), json!({"horas": d.hours, "canciones": d.songs}))).collect();
        json!({"canciones": self.songs.iter().map(track_json).collect::<Vec<_>>(), "dias": days}).to_string().into_bytes()
    }

    /// Guarda lo nuevo. Sin apuro espera un rato entre una vez y otra.
    pub fn save(&mut self, now: bool) {
        if self.changed && (now || self.saved.is_none_or(|s| s.elapsed() > SAVE)) {
            // Si no se puede guardar, se vuelve a intentar con lo que siga.
            let _ = crate::store::write(&file(), &self.encode());
            (self.changed, self.saved) = (false, Some(Instant::now()));
        }
    }

    /// Se llama seguido. `playing`: lo que suena en esta PC y por dónde va.
    pub fn follow(&mut self, playing: Option<(&Track, u64)>) {
        let last = self.tick.take();
        let Some((track, at)) = playing else { return self.save(self.changed) };
        self.tick = Some(Instant::now());
        if let Some(last) = last {
            // Si la PC durmió un rato, eso no es música.
            let passed = last.elapsed().as_secs_f32().min(3.);
            let (day, hour) = hora::local();
            self.hear(track, at, passed, day, hour);
        }
        self.save(false);
    }

    fn hear(&mut self, track: &Track, at: u64, passed: f32, day: i64, hour: usize) {
        if track.uri.is_empty() {
            return;
        }
        if self.run.uri != track.uri || at + 10_000 < self.run.at && at < 5000 {
            self.run = Run { uri: track.uri.clone(), ..Run::default() };
        }
        self.run.at = at;
        self.run.heard += passed;
        self.rest += passed;
        let whole = self.rest.floor();
        self.rest -= whole;
        let enough = if track.ms > 0 { ENOUGH.min(track.ms as f32 / 2000.) } else { ENOUGH };
        let counts = !self.run.counted && self.run.heard >= enough;
        if whole < 1. && !counts {
            return;
        }
        self.run.counted |= counts;
        let songs = &mut self.songs;
        let nth = *self.known.entry(track.uri.clone()).or_insert_with(|| {
            songs.push(Track { mark: 0, added: 0, at: 0, ..track.clone() });
            songs.len() - 1
        });
        let d = self.days.entry(day).or_default();
        d.hours[hour.min(23)] += whole as u32;
        let spot = d.songs.iter().position(|s| s.0 == nth).unwrap_or_else(|| {
            d.songs.push((nth, 0, 0));
            d.songs.len() - 1
        });
        d.songs[spot].1 += u32::from(counts);
        d.songs[spot].2 += whole as u32;
        self.changed = true;
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    /// El primer día anotado.
    pub fn first(&self) -> Option<i64> {
        self.days.keys().next().copied()
    }

    /// Segundos escuchados entre esos días, con los dos incluidos.
    pub fn seconds(&self, from: i64, to: i64) -> u32 {
        self.days.range(from..=to).flat_map(|d| d.1.hours).sum()
    }

    /// Cuántos de esos días hubo música.
    pub fn active(&self, from: i64, to: i64) -> usize {
        (from..=to).filter(|d| self.counts(*d)).count()
    }

    pub fn counts(&self, day: i64) -> bool {
        self.days.get(&day).is_some_and(|d| d.hours.iter().sum::<u32>() >= COUNTS)
    }

    pub fn hours(&self, from: i64, to: i64) -> [u32; 24] {
        let mut all = [0; 24];
        for d in self.days.range(from..=to) {
            all.iter_mut().zip(d.1.hours).for_each(|(a, h)| *a += h);
        }
        all
    }

    /// Días seguidos con música hasta hoy. Si hoy todavía no sonó nada, la de ayer sigue viva.
    pub fn streak(&self, today: i64) -> u32 {
        let mut day = if self.counts(today) { today } else { today - 1 };
        let mut long = 0;
        while self.counts(day) {
            (long, day) = (long + 1, day - 1);
        }
        long
    }

    /// La racha más larga.
    pub fn longest(&self) -> u32 {
        let (mut most, mut long, mut last) = (0, 0, i64::MIN);
        for day in self.days.keys().copied().filter(|d| self.counts(*d)) {
            long = if last + 1 == day { long + 1 } else { 1 };
            (most, last) = (most.max(long), day);
        }
        most
    }

    /// Las canciones más escuchadas entre esos días.
    pub fn songs(&self, from: i64, to: i64) -> Vec<Loved<&Track>> {
        let mut all: HashMap<usize, (u32, u32)> = HashMap::new();
        for (nth, times, seconds) in self.days.range(from..=to).flat_map(|d| &d.1.songs) {
            let a = all.entry(*nth).or_default();
            *a = (a.0 + times, a.1 + seconds);
        }
        let mut all: Vec<_> = all.into_iter().filter(|a| a.1.0 > 0).collect();
        all.sort_by_key(|(nth, (times, seconds))| (std::cmp::Reverse((*times, *seconds)), *nth));
        all.into_iter().map(|(nth, (times, seconds))| Loved { what: &self.songs[nth], times, seconds }).collect()
    }

    /// Los artistas con más tiempo entre esos días. Cada uno va con una canción suya, por la portada.
    pub fn artists(&self, from: i64, to: i64) -> Vec<Loved<&Track>> {
        let mut all: Vec<Loved<&Track>> = Vec::new();
        for s in self.songs(from, to) {
            let name = |t: &Track| t.artist.as_ref().map_or_else(|| t.artists.clone(), |a| a.1.clone());
            match all.iter_mut().find(|a| name(a.what) == name(s.what)) {
                Some(a) => (a.times, a.seconds) = (a.times + s.times, a.seconds + s.seconds),
                None => all.push(s),
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.seconds));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(uri: &str, artist: &str) -> Track {
        Track { uri: uri.into(), name: uri.into(), artists: artist.into(), artist: Some((artist.into(), artist.into())), ms: 200_000, ..Track::default() }
    }

    /// Tantos segundos de esa canción, desde el principio.
    fn listen(d: &mut Diary, t: &Track, seconds: u64, day: i64, hour: usize) {
        for s in 0..seconds * 2 {
            d.hear(t, s * 500, 0.5, day, hour);
        }
    }

    #[test]
    fn cuenta_las_veces_y_el_tiempo() {
        let mut d = Diary::default();
        let (a, b) = (song("a", "Lila"), song("b", "Marta"));
        listen(&mut d, &a, 40, 100, 9);
        // Empezó otra vez: es otra escucha.
        listen(&mut d, &a, 40, 100, 10);
        // Muy poco para contar, pero el tiempo suma.
        listen(&mut d, &b, 20, 100, 10);
        listen(&mut d, &song("c", "Lila"), 100, 101, 23);
        assert_eq!((d.seconds(100, 100), d.seconds(100, 101)), (100, 200));
        let top = d.songs(100, 101);
        assert_eq!(top.iter().map(|s| (s.what.uri.as_str(), s.times, s.seconds)).collect::<Vec<_>>(), [("a", 2, 80), ("c", 1, 100)]);
        let artists = d.artists(100, 101);
        assert_eq!((artists.len(), artists[0].seconds, artists[0].times), (1, 180, 3));
        assert_eq!((d.hours(100, 101)[10], d.hours(100, 101)[23]), (60, 100));
    }

    #[test]
    fn la_racha_aguanta_hasta_que_termina_el_dia() {
        let mut d = Diary::default();
        for day in [90, 91, 92, 93, 98, 99] {
            listen(&mut d, &song("a", "Lila"), 70, day, 9);
        }
        listen(&mut d, &song("a", "Lila"), 10, 100, 9);
        assert_eq!((d.streak(99), d.streak(100), d.streak(101), d.longest()), (2, 2, 0, 4));
        assert_eq!(d.active(90, 100), 6);
    }

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let mut d = Diary::default();
        listen(&mut d, &song("a", "Lila"), 45, 20_000, 3);
        let again = Diary::parse(&d.encode()).unwrap();
        assert_eq!((again.days, again.known), (d.days, d.known));
        assert!(Diary::parse(b"{}").is_none() && Diary::parse(b"no").is_none());
    }
}
