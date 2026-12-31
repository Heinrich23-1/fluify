//! Spotify tiene copias de una misma canción, cada una con su código. Las del mismo álbum se ven
//! iguales, y para Fluify son la misma; las de otro álbum son canciones distintas. Además, al tocar
//! una puede hacer sonar otra copia, la que se puede escuchar en cada país: ahí lo que suena se
//! anota con el código de la que se eligió.

use crate::api::{Api, Play, Source, Track, split};
use crate::app::{App, job, post};
use crate::player::Item;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Dos copias pueden diferir en un poco de silencio.
const SLACK: u32 = 2500;
/// Me gusta se lee entero hasta esta cantidad.
const MOST: usize = 5000;
/// Lo que el reproductor puede restarle a una canción con crossfade.
const SHORTER: std::ops::RangeInclusive<u64> = 800..=13_000;

/// Título y artista, sin mirar mayúsculas. `None` si falta alguno.
fn key(t: &Track) -> Option<u64> {
    key_of(&t.name, singer(t))
}

fn singer(t: &Track) -> &str {
    match &t.artist {
        Some((_, name)) => name,
        None => t.artists.split(", ").next().unwrap_or_default(),
    }
}

/// Título, artista y álbum: con los tres iguales es la misma canción, aunque el código sea otro.
pub fn same(t: &Track) -> Option<u64> {
    let parts = [&t.name, singer(t), &t.album].map(|p| p.trim().to_lowercase());
    // Se guarda en el disco: no puede cambiar de una versión a otra.
    let hash = parts.join("\n").bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    parts.iter().all(|p| !p.is_empty()).then_some(hash)
}

fn key_of(name: &str, artist: &str) -> Option<u64> {
    let all = format!("{}\n{}", name.trim().to_lowercase(), artist.trim().to_lowercase());
    (!name.trim().is_empty() && !artist.trim().is_empty()).then(|| crate::ui::id(all))
}

/// Si `told` puede ser lo que dura una canción de `long`. Con crossfade llega más corta.
fn near(long: u32, told: u32) -> bool {
    fits(long, told, crate::player::fade_ms())
}

fn fits(long: u32, told: u32, fade: u32) -> bool {
    long.abs_diff(told) <= SLACK || (fade > 0 && long.abs_diff(told + fade) <= 600)
}

type Row = (String, u64, u32);

/// Las canciones que se vieron, y las de lo que se puso a sonar.
#[derive(Default)]
pub struct Twins {
    /// De cada código, qué canción es y cuánto dura.
    known: HashMap<String, (u64, u32)>,
    /// De cada código, su título, artista y álbum.
    alike: HashMap<String, u64>,
    /// Los códigos que están en Me gusta de cada canción.
    loved: HashMap<u64, Vec<String>>,
    /// Lo que se eligió escuchar.
    chosen: Vec<Row>,
}

impl Twins {
    pub fn learn(&mut self, t: &Track) {
        self.note(t);
        if t.ms > 0 && let Some(key) = key(t) {
            self.known.insert(t.uri.clone(), (key, t.ms as u32));
        }
    }

    /// Lo que dice el reproductor vale mientras Spotify no diga otra cosa.
    pub fn guess(&mut self, t: &Track) {
        self.note(t);
        if t.ms > 0 && let Some(key) = key(t) {
            let old = self.known.entry(t.uri.clone()).or_insert((key, 0));
            old.1 = old.1.max(t.ms as u32);
        }
    }

    fn note(&mut self, t: &Track) {
        if let Some(same) = same(t) {
            self.alike.insert(t.uri.clone(), same);
        }
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    fn love(&mut self, uri: &str) {
        let Some(same) = self.alike.get(uri) else { return };
        let all = self.loved.entry(*same).or_default();
        if !all.iter().any(|u| u == uri) {
            all.push(uri.to_owned());
        }
    }

    /// Los códigos de la misma canción que cumplen esto, entre los que están en Me gusta.
    fn loved_twins(&self, uri: &str, still: impl Fn(&str) -> bool) -> impl Iterator<Item = &str> {
        self.alike.get(uri).and_then(|same| self.loved.get(same)).into_iter().flatten().map(String::as_str).filter(move |u| still(u))
    }

    /// Se sabe cuánto dura de verdad.
    pub fn knows(&self, uri: &str) -> bool {
        self.known.contains_key(uri)
    }

    /// Cuánto dura de verdad. Con crossfade, el reproductor la informa más corta.
    pub fn length(&self, uri: &str, told: u64) -> u64 {
        match self.known.get(uri) {
            Some((_, ms)) if SHORTER.contains(&u64::from(*ms).saturating_sub(told)) => u64::from(*ms),
            _ => told,
        }
    }

    fn choose<'a>(&mut self, tracks: impl Iterator<Item = &'a Track>) {
        self.chosen = tracks.filter_map(|t| Some((t.uri.clone(), key(t)?, t.ms as u32))).collect();
    }

    /// Le pone a lo que suena el código de la que se eligió, y dice si cambió. Si esa copia
    /// también está entre lo elegido, es ella.
    pub fn restore(&self, item: &mut Item) -> bool {
        if self.chosen.iter().any(|c| c.0 == item.uri) {
            return false;
        }
        let artist = item.artist.as_ref().map_or_else(|| item.artists.split(", ").next().unwrap_or_default(), |(_, name)| name);
        let Some(key) = key_of(&item.name, artist) else { return false };
        let Some((uri, ..)) = self.chosen.iter().find(|c| c.1 == key && near(c.2, item.ms as u32)) else { return false };
        item.uri.clone_from(uri);
        true
    }
}

impl App {
    /// Anota si una canción está en Me gusta.
    pub fn love(&mut self, uri: &str, on: bool) {
        self.likes.insert(uri.to_owned(), on);
        if on {
            self.twins.love(uri);
        }
    }

    fn loves(&self, uri: &str) -> bool {
        self.likes.get(uri) == Some(&true)
    }

    pub fn liked(&self, uri: &str) -> bool {
        self.loves(uri) || self.twins.loved_twins(uri, |twin| self.loves(twin)).next().is_some()
    }

    /// Los códigos con los que esta canción está en Me gusta: puede estar más de una vez.
    pub fn loved_as(&self, uri: &str) -> Vec<String> {
        let own = self.loves(uri).then_some(uri);
        let twins = self.twins.loved_twins(uri, |twin| twin != uri && self.loves(twin));
        own.into_iter().chain(twins).map(str::to_owned).collect()
    }

    /// Lee Me gusta entero, para reconocer copias. Si no cambió desde la última vez, no pide nada.
    /// `first` es la primera página, que ya se pidió.
    pub fn read_likes(&self, first: Vec<Track>, total: usize) {
        let Some(api) = self.api.clone() else { return };
        job(move || {
            let old = load();
            let all = gather(&api, &first, total, &old);
            if all != old {
                save(&all);
            }
            post(move |app| {
                for (uri, same) in all {
                    app.twins.alike.entry(uri.clone()).or_insert(same);
                    // Lo que se tocó mientras tanto vale más.
                    if *app.likes.entry(uri.clone()).or_insert(true) {
                        app.twins.love(&uri);
                    }
                }
            });
        });
    }

    /// Anota qué se eligió escuchar.
    pub fn choose_songs(&mut self, what: &Play) {
        self.twins.chosen.clear();
        match what {
            Play::Tracks(uris) => {
                let known = &self.twins.known;
                self.twins.chosen = uris.iter().filter_map(|u| known.get(u).map(|(key, ms)| (u.clone(), *key, *ms))).collect();
            }
            Play::Context { uri, .. } => {
                if self.view.next.is_none() && self.view.place.source == Some(Source::Item(uri.clone())) {
                    return self.twins.choose(self.view.tracks.iter());
                }
                let (Some(api), Some(("playlist", _))) = (self.api.clone(), split(uri)) else { return };
                let list = uri.clone();
                job(move || {
                    let Ok(tracks) = api.inside(&list) else { return };
                    post(move |app| {
                        if matches!(app.playing_from(), Some(Play::Context { uri, .. }) if *uri == list) {
                            app.twins.choose(tracks.iter());
                        }
                    });
                });
            }
        }
    }
}

/// Una de Me gusta: su código, y su título, artista y álbum.
type Loved = (String, u64);

fn gather(api: &Api, first: &[Track], total: usize, old: &[Loved]) -> Vec<Loved> {
    let mut all: Vec<Loved> = Vec::new();
    let (mut page, mut seen) = (first.to_vec(), 0);
    loop {
        if page.is_empty() {
            return all;
        }
        seen += page.len();
        for t in &page {
            // Desde acá es lo que ya estaba guardado, si no se quitó ninguna.
            if old.first().is_some_and(|o| o.0 == t.uri) && all.len() + old.len() == total {
                all.extend_from_slice(old);
                return all;
            }
            all.extend(same(t).map(|same| (t.uri.clone(), same)));
        }
        if seen >= total.min(MOST) {
            return all;
        }
        std::thread::sleep(Duration::from_millis(150));
        page = match api.page(&Source::Liked, seen) {
            Ok(page) => page.tracks,
            // Con lo que hay alcanza por ahora; la próxima vez se completa.
            Err(_) => return if old.len() > all.len() { old.to_vec() } else { all },
        };
    }
}

fn file() -> PathBuf {
    crate::store::data_dir().join("gustadas.json")
}

pub fn forget_file() {
    let _ = std::fs::remove_file(file());
}

fn load() -> Vec<Loved> {
    std::fs::read(file()).map(|b| parse(&b)).unwrap_or_default()
}

fn parse(bytes: &[u8]) -> Vec<Loved> {
    let v: Value = serde_json::from_slice(bytes).unwrap_or_default();
    v.as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_str()?.to_owned(), r[1].as_u64()?))).collect()
}

fn save(all: &[Loved]) {
    // Si no se puede guardar, la próxima vez se vuelve a leer.
    let _ = crate::store::write(&file(), json!(all).to_string().as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(uri: &str, name: &str, ms: u64) -> Track {
        Track { uri: uri.into(), name: name.into(), artists: "Ana, Leo".into(), ms, ..Track::default() }
    }

    #[test]
    fn reconoce_la_duracion_real() {
        let mut twins = Twins::default();
        twins.learn(&song("a", "Marea", 233_490));
        assert_eq!(twins.length("a", 221_490), 233_490);
        assert_eq!(twins.length("a", 233_490), 233_490);
        assert_eq!(twins.length("a", 150_000), 150_000);
        assert_eq!(twins.length("b", 150_000), 150_000);
    }

    #[test]
    fn misma_cancion_del_mismo_album() {
        let on = |uri: &str, album: &str| Track { album: album.into(), ..song(uri, "Marea", 1) };
        assert_eq!(same(&on("a", "Alba")), same(&on("b", "alba ")));
        assert_ne!(same(&on("a", "Alba")), same(&on("b", "Grandes éxitos")));
        assert_eq!(same(&song("a", "Marea", 1)), None);
        let mut twins = Twins::default();
        [on("a", "Alba"), on("b", "Alba"), on("c", "Grandes éxitos")].iter().for_each(|t| twins.learn(t));
        twins.love("a");
        let found = |twins: &Twins, uri: &str| twins.loved_twins(uri, |_| true).map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(found(&twins, "b"), ["a"]);
        assert_eq!(twins.loved_twins("b", |_| false).count(), 0);
        assert!(found(&twins, "c").is_empty());
        // Las dos copias guardadas: al sacarla se van las dos.
        twins.love("b");
        assert_eq!(found(&twins, "b"), ["a", "b"]);
    }

    #[test]
    fn se_guarda_y_se_lee() {
        let all = vec![("a".to_owned(), u64::MAX), ("b".to_owned(), 7)];
        assert_eq!(parse(json!(all).to_string().as_bytes()), all);
        assert!(parse(b"roto").is_empty());
    }

    #[test]
    fn lo_que_suena_lleva_el_codigo_elegido() {
        let mut twins = Twins::default();
        let heard = |uri: &str, name: &str, ms: u64| {
            crate::app::item_of(song(uri, name, ms))
        };
        let after = |twins: &Twins, mut item: Item| {
            twins.restore(&mut item);
            item.uri
        };
        twins.choose([song("a", "Marea", 233_490)].iter());
        assert_eq!(after(&twins, heard("b", "marea", 233_493)), "a");
        assert_eq!(after(&twins, heard("b", "Marea - En vivo", 233_493)), "b");
        assert_eq!(after(&twins, heard("b", "Marea", 200_000)), "b");
        // Con las dos copias en la lista, cada una es la suya.
        twins.choose([song("a", "Marea", 233_490), song("b", "Marea", 233_493)].iter());
        assert_eq!(after(&twins, heard("b", "Marea", 233_493)), "b");
        assert!(fits(233_490, 221_490, 12_000) && !fits(233_490, 221_490, 0));
    }
}
