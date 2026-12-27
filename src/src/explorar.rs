//! Explorar: géneros y momentos en tarjetas. Spotify ya no da sus categorías a las apps
//! personales, así que son propias y lo que muestran sale del buscador.

use crate::api::{Api, Error, Page, Tile, Track, encode, items, next, tile, track};
use crate::app::{Act, App, Place};
use crate::api::Source;
use crate::hora;
use crate::idioma::tr;
use crate::ui::*;
use crate::view::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

pub const COMPASS: &str = "M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17zM15.700 8.300l-2.100 5.300-5.300 2.100 2.100-5.300z";

struct Genre {
    /// En español. No cambia: con esto se guarda su portada.
    name: &'static str,
    color: u32,
    /// Lo que se busca para encontrar playlists.
    words: &'static str,
    /// Filtro de canciones. Vacío si no es un género. `{}` es el año.
    songs: &'static str,
}

const fn genre(name: &'static str, color: u32, words: &'static str, songs: &'static str) -> Genre {
    Genre { name, color, words, songs }
}

/// En qué parte de la página va cada una lo dice su filtro: ver `parts`.
const ALL: [Genre; 72] = [
    genre("Lo nuevo del año", 0x0f8f63, "éxitos {}", "year:{}"),
    genre("Pop", 0xc2407a, "pop hits", "genre:pop"),
    genre("Latina", 0xd0661f, "latin hits", "genre:latin"),
    genre("Reggaetón", 0x7a3fc4, "reggaeton", "genre:reggaeton"),
    genre("Rock", 0xb0323a, "rock clásico", "genre:rock"),
    genre("Hip hop", 0x3a5bc7, "hip hop", "genre:\"hip hop\""),
    genre("Cumbia", 0x1c8a94, "cumbia", "genre:cumbia"),
    genre("Electrónica", 0x4a3ad0, "electrónica", "genre:edm"),
    genre("Fiesta", 0xb8328f, "fiesta", ""),
    genre("Rock en español", 0x8f4a24, "rock en español", "genre:\"rock en espanol\""),
    genre("Trap", 0x4c5a68, "trap latino", "genre:trap"),
    genre("Indie", 0x5f8130, "indie", "genre:indie"),
    genre("Entrenar", 0x2f6f8f, "entrenamiento gym", ""),
    genre("K-pop", 0xc04f9d, "k-pop", "genre:k-pop"),
    genre("Anime", 0x2f64c9, "anime openings", "genre:anime"),
    genre("Relajarse", 0x3b7f74, "chill relax", ""),
    genre("R&B", 0x74386f, "r&b", "genre:r&b"),
    genre("Metal", 0x4b4b52, "metal", "genre:metal"),
    genre("Videojuegos", 0x2c7f4f, "gaming", ""),
    genre("Salsa y bachata", 0xc2542f, "salsa bachata", "genre:salsa"),
    genre("Folclore", 0x7d6428, "folclore", "genre:folklore"),
    genre("Concentrarse", 0x35618a, "concentración estudiar", ""),
    genre("Jazz", 0x8c5a1e, "jazz", "genre:jazz"),
    genre("Clásica", 0x6b5b86, "música clásica", "genre:classical"),
    genre("En la ruta", 0xa8542a, "road trip", ""),
    genre("Dormir", 0x3a3f7c, "dormir", ""),
    genre("Romántica", 0xb23b52, "románticas", ""),
    genre("Rock alternativo", 0x7a3b52, "rock alternativo", "genre:alternative"),
    genre("Hard rock", 0x8f2f24, "hard rock", "genre:\"hard rock\""),
    genre("Punk", 0xa33a86, "punk rock", "genre:punk"),
    genre("Grunge", 0x55604a, "grunge", "genre:grunge"),
    genre("House", 0x2d7fd0, "house music", "genre:house"),
    genre("Techno", 0x3d4450, "techno", "genre:techno"),
    genre("Trance", 0x5a49c8, "trance", "genre:trance"),
    genre("Drum and bass", 0xb0561c, "drum and bass", "genre:\"drum and bass\""),
    genre("Dubstep", 0x4f8a2a, "dubstep", "genre:dubstep"),
    genre("Phonk", 0x8a2440, "phonk", "genre:phonk"),
    genre("Lo-fi", 0x6f7f9c, "lofi beats", "genre:lo-fi"),
    genre("Soul", 0xa8642c, "soul", "genre:soul"),
    genre("Funk", 0xc98a1c, "funk", "genre:funk"),
    genre("Disco", 0xc23fae, "disco hits", "genre:disco"),
    genre("Blues", 0x2c5a94, "blues", "genre:blues"),
    genre("Country", 0xa87838, "country hits", "genre:country"),
    genre("Folk", 0x6c8148, "indie folk", "genre:folk"),
    genre("Reggae", 0x3a8f3e, "reggae", "genre:reggae"),
    genre("Ska", 0x5c5c5c, "ska", "genre:ska"),
    genre("J-pop", 0xd0607a, "j-pop", "genre:j-pop"),
    genre("Afrobeats", 0xc26a1a, "afrobeats", "genre:afrobeats"),
    genre("Cuarteto", 0xc0463a, "cuarteto cordobés", "genre:cuarteto"),
    genre("Tango", 0x7d2430, "tango", "genre:tango"),
    genre("Merengue", 0xd07a2a, "merengue", "genre:merengue"),
    genre("Vallenato", 0xa8902a, "vallenato", "genre:vallenato"),
    genre("Bolero", 0x8c3a5c, "boleros", "genre:bolero"),
    genre("Regional mexicana", 0x2f8a58, "regional mexicano", "genre:\"regional mexican\""),
    genre("Corridos", 0x8a6a3c, "corridos tumbados", "genre:corrido"),
    genre("Flamenco", 0xb83028, "flamenco", "genre:flamenco"),
    genre("Brasileña", 0x2f9a4a, "música brasileira", "genre:mpb"),
    genre("Cristiana", 0x5f86b8, "música cristiana", "genre:christian"),
    genre("Gospel", 0xb8923a, "gospel", "genre:gospel"),
    genre("Bandas sonoras", 0x465a86, "bandas sonoras películas", "genre:soundtrack"),
    genre("Infantil", 0xe07a3a, "canciones infantiles", "genre:children"),
    genre("Años 2000", 0x3a78b0, "hits 2000s", "year:2000-2009"),
    genre("Años 90", 0xa04488, "hits 90s", "year:1990-1999"),
    genre("Años 80", 0x6a3ec0, "hits 80s", "year:1980-1989"),
    genre("Años 70", 0xa8702a, "hits 70s", "year:1970-1979"),
    genre("Años 60", 0x8a8238, "hits 60s", "year:1960-1969"),
    genre("Cocinar", 0xa85a3a, "música para cocinar", ""),
    genre("Correr", 0x2f8f7a, "música para correr", ""),
    genre("Tristes", 0x3f5878, "canciones tristes", ""),
    genre("Acústicas", 0x8c6e4a, "acústico", ""),
    genre("Karaoke", 0xb8408c, "karaoke para cantar", ""),
    genre("Navidad", 0x9c2b30, "navidad", ""),
];

/// Cuánto dura la portada de una tarjeta antes de buscar otra.
const FRESH: i64 = 30 * 86_400;
/// Pausa entre pedidos, para no agotar los que Spotify le permite a la cuenta.
const PAUSE: Duration = Duration::from_millis(350);
/// Playlists que se muestran de lo que no es un género.
const LISTS: usize = 40;
/// En cuántas tiras se corta la portada de una tarjeta.
pub const STRIPS: usize = 6;
pub const EASE: [f32; 4] = [0.4, 0., 0.2, 1.];

fn year(text: &str) -> String {
    text.replace("{}", &hora::year().to_string())
}

fn lists_path(g: &Genre, offset: usize) -> String {
    format!("/search?type=playlist&limit=10&offset={offset}&q={}", encode(&year(g.words)))
}

fn songs_path(q: &str, offset: usize) -> String {
    format!("/search?type=track&limit=10&offset={offset}&q={}", encode(&year(q)))
}

fn lists(v: &Value) -> Vec<Tile> {
    items(&v["playlists"]).iter().filter_map(tile).collect()
}

fn songs(v: &Value) -> Vec<Track> {
    items(&v["tracks"]).iter().filter_map(|t| track(t, None)).collect()
}

/// Los álbumes de esas canciones, sin repetir.
fn albums(tracks: &[Track]) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    for t in tracks.iter().filter(|t| !t.album_uri.is_empty()) {
        if out.iter().all(|a| a.uri != t.album_uri) {
            let note = t.artist.as_ref().map_or_else(|| t.artists.clone(), |a| a.1.clone());
            out.push(Tile { uri: t.album_uri.clone(), name: t.album.clone(), note, cover: t.cover.clone(), ..Tile::default() });
        }
    }
    out
}

/// Lo que hay adentro de una tarjeta.
pub fn page(api: &Api, nth: usize, offset: usize) -> Result<Page, Error> {
    let g = &ALL[nth.min(ALL.len() - 1)];
    if g.songs.is_empty() {
        let v = api.kept(&lists_path(g, offset))?;
        return Ok(Page { tiles: lists(&v), next: next(&v["playlists"], offset).filter(|n| *n < LISTS), ..Page::default() });
    }
    let mut v = api.kept(&songs_path(g.songs, offset))?;
    let mut tracks = songs(&v);
    if offset > 0 {
        return Ok(Page { tracks, next: next(&v["tracks"], offset), ..Page::default() });
    }
    let found = api.kept(&lists_path(g, 0));
    let mut more = next(&v["tracks"], 0);
    if tracks.is_empty() {
        // Un género que Spotify no conoce con ese nombre.
        (v, more) = (api.kept(&songs_path(g.words, 0))?, None);
        tracks = songs(&v);
    }
    let found = match found {
        Ok(v) => lists(&v),
        Err(_) if !tracks.is_empty() => Vec::new(),
        Err(e) => return Err(e),
    };
    let groups = [(tr("Playlists"), found), (tr("Álbumes"), albums(&tracks))];
    Ok(Page { groups: groups.into_iter().filter(|g| !g.1.is_empty()).collect(), tracks, next: more, ..Page::default() })
}

/// La portada de cada tarjeta, y cuándo se eligió.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Covers(HashMap<String, (i64, String)>);

fn file() -> PathBuf {
    crate::store::data_dir().join("explorar.json")
}

impl Covers {
    pub fn load() -> Self {
        std::fs::read(file()).ok().and_then(|b| Self::parse(&b)).unwrap_or_default()
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        let all = v.as_object()?.iter().filter_map(|(k, c)| Some((k.clone(), (c[0].as_i64()?, c[1].as_str()?.to_owned()))));
        Some(Self(all.collect()))
    }

    fn encode(&self) -> Vec<u8> {
        let all: serde_json::Map<String, Value> = self.0.iter().map(|(k, c)| (k.clone(), json!([c.0, c.1]))).collect();
        Value::Object(all).to_string().into_bytes()
    }

    fn save(&self) {
        // Si no se puede guardar, la próxima vez se vuelve a buscar.
        let _ = crate::store::write(&file(), &self.encode());
    }

    pub fn forget() {
        let _ = std::fs::remove_file(file());
    }

    fn of(&self, g: &Genre) -> &str {
        self.0.get(g.name).map_or("", |c| c.1.as_str())
    }

    fn fresh(&self, g: &Genre, now: i64) -> bool {
        self.0.get(g.name).is_some_and(|c| (0..FRESH).contains(&(now - c.0)))
    }

    /// La primera que no esté en otra tarjeta.
    fn choose(&mut self, g: &Genre, found: &[String], now: i64) {
        let used = |url: &String| self.0.iter().any(|(k, c)| k != g.name && c.1 == *url);
        let pick = found.iter().find(|u| !used(u)).or(found.first());
        if let Some(url) = pick.cloned().or_else(|| self.0.get(g.name).map(|c| c.1.clone())) {
            self.0.insert(g.name.to_owned(), (now, url));
        }
    }
}

fn candidates(api: &Api, g: &Genre) -> Result<Vec<String>, Error> {
    let mut all: Vec<String> = Vec::new();
    if !g.songs.is_empty() {
        all = songs(&api.kept(&songs_path(g.songs, 0))?).into_iter().map(|t| t.cover).collect();
    }
    if all.is_empty() {
        all = lists(&api.kept(&lists_path(g, 0))?).into_iter().map(|t| t.cover).collect();
    }
    all.retain(|u| !u.is_empty());
    Ok(all)
}

impl App {
    pub fn explore_place() -> Place {
        Place { source: Some(Source::Explore), title: tr("Explorar").into(), note: tr("Géneros y momentos").into(), ..Place::home() }
    }

    pub fn genre_place(&self, nth: usize) -> Place {
        let g = &ALL[nth.min(ALL.len() - 1)];
        Place { source: Some(Source::Genre(nth)), title: tr(g.name).into(), cover: self.genres.of(g).into(), ..Place::home() }
    }

    /// Busca las portadas que falten, de a una y sin apuro.
    pub fn gather_genres(&mut self) {
        let now = hora::now();
        let missing: Vec<usize> = (0..ALL.len()).filter(|i| !self.genres.fresh(&ALL[*i], now)).collect();
        let Some(api) = self.api.clone().filter(|_| !self.gathering && !missing.is_empty()) else { return };
        self.gathering = true;
        std::thread::spawn(move || {
            for i in missing {
                match candidates(&api, &ALL[i]) {
                    Ok(found) => crate::app::post(move |app| {
                        app.genres.choose(&ALL[i], &found, now);
                        app.genres.save();
                    }),
                    // Con el límite de Spotify o sin internet, sigue la próxima vez.
                    Err(_) => break,
                }
                std::thread::sleep(PAUSE);
            }
            crate::app::post(|app| app.gathering = false);
        });
    }
}

/// Las partes de la página, con los números de sus tarjetas.
fn parts() -> [(&'static str, Vec<usize>); 3] {
    let of = |fits: fn(&str) -> bool| (0..ALL.len()).filter(|i| fits(ALL[*i].songs)).collect();
    [(tr("Géneros"), of(|s| s.starts_with("genre:"))), (tr("Momentos"), of(str::is_empty)), (tr("Épocas"), of(|s| s.starts_with("year:")))]
}

/// Las tarjetas. Devuelve dónde terminan.
pub fn cards(app: &App, ui: &mut U, x: f32, top: f32, w: f32) -> f32 {
    let gap = 14.;
    let cols = (w / 235.).floor().max(2.) as usize;
    let each = (w - gap * (cols - 1) as f32) / cols as f32;
    let tall = (each * 0.56).clamp(112., 156.);
    let (mut y, mut nth) = (top, 0);
    for (name, all) in parts() {
        heading(ui, x, y + 14., name);
        y += 46.;
        for (i, genre) in all.iter().enumerate() {
            let r = rect(x + (i % cols) as f32 * (each + gap), y + (i / cols) as f32 * (tall + gap), each, tall);
            if ui.visible(rect(r.x, r.y - 10., r.w, r.h + 50.)) {
                let t = curve([0.2, 0.8, 0.2, 1.], ui.since(app.view.since, (nth as f32).min(16.) * 0.03, 0.5));
                ui.group(t, (0., (1. - t) * 26.), 1., (0., 0.), |ui| card(app, ui, r, *genre, &ALL[*genre]));
            }
            nth += 1;
        }
        y += all.len().div_ceil(cols) as f32 * (tall + gap) + 24.;
    }
    y
}

fn card(app: &App, ui: &mut U, r: Rect, nth: usize, g: &Genre) {
    let key = id(("género", nth));
    let hot = ui.hit(key, r, Act::Genre(nth));
    let at = ui.glide(key, f32::from(u8::from(hot)), 0.6);
    let on = curve(EASE, at);
    let c = rgb(g.color);
    // Las tiras están corridas, y al señalar la tarjeta se acomodan de izquierda a derecha.
    let shift: [f32; STRIPS] = std::array::from_fn(|i| {
        let own = curve(EASE, (at * 1.4 - i as f32 * 0.08).clamp(0., 1.));
        (1. - own) * if i % 2 == 0 { -0.15 } else { 0.15 }
    });
    ui.fill(r, 14., blend(c, rgb(0x000000), 0.72));
    ui.strips(r, 14., app.genres.of(g), mix(0.66, 0.96, on), &shift);
    ui.veil(r, 14., [0., 0., 0., 0.], [0., 0., 0., 0.82]);
    let line = blend(c, rgb(0xffffff), 0.22);
    ui.fill(rect(r.x + 16., r.bottom() - 16., mix(30., r.w - 32., on), 4.), 2., line);
    let lines = ui.wrap(tr(g.name), b(21.), r.w - 32., 2);
    for (l, text) in lines.iter().enumerate() {
        let up = (lines.len() - 1 - l) as f32 * 25.;
        ui.write(r.x + 16., r.bottom() - 36. - up, text, b(21.), rgb(0xffffff), r.w - 32.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_tarjetas_no_se_repiten() {
        for (i, g) in ALL.iter().enumerate() {
            assert!(ALL[..i].iter().all(|o| o.name != g.name && o.words != g.words), "{}", g.name);
            assert!(!g.words.is_empty());
        }
    }

    #[test]
    fn cada_tarjeta_va_en_una_parte() {
        let mut all: Vec<usize> = parts().into_iter().flat_map(|p| p.1).collect();
        all.sort_unstable();
        assert!(all.into_iter().eq(0..ALL.len()));
    }

    #[test]
    fn cada_tarjeta_con_su_portada() {
        let mut c = Covers::default();
        let urls = ["a".to_owned(), "b".to_owned()];
        c.choose(&ALL[1], &urls, 5);
        c.choose(&ALL[2], &urls, 5);
        c.choose(&ALL[3], &[], 5);
        assert_eq!((c.of(&ALL[1]), c.of(&ALL[2]), c.of(&ALL[3])), ("a", "b", ""));
        // Al renovarla, la propia no cuenta como usada.
        c.choose(&ALL[1], &urls, 9);
        assert_eq!(c.of(&ALL[1]), "a");
        assert!(c.fresh(&ALL[1], 10) && !c.fresh(&ALL[1], 9 + FRESH));
        assert_eq!(Covers::parse(&c.encode()), Some(c));
    }

    #[test]
    fn de_las_canciones_salen_sus_albumes() {
        let t = |uri: &str, name: &str| Track { album_uri: uri.into(), album: name.into(), artists: "Lila, Marta".into(), ..Track::default() };
        let all = albums(&[t("a1", "Uno"), t("a2", "Dos"), t("a1", "Uno"), t("", "")]);
        assert_eq!(all.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Uno", "Dos"]);
        assert!(songs_path("year:{}", 0).ends_with(&format!("q=year%3A{}", hora::year())));
    }
}
