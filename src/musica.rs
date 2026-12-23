//! La música propia: archivos de esta PC que se suman a mano. Solo se guarda dónde están.

use crate::api::Track;
use crate::archivos;
use crate::foto::Photo;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Así empieza el nombre de cada canción propia, para no confundirla con una de Spotify.
pub const OWN: &str = "local:";
/// Y así el de su carátula.
pub const COVER: &str = "archivo:";
/// Lo más que se suma de una vez, por si se elige un disco entero sin querer.
const MOST: usize = 5000;

pub fn is_own(uri: &str) -> bool {
    uri.starts_with(OWN)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub path: PathBuf,
    pub track: Track,
}

#[derive(Default)]
pub struct Music {
    pub all: Vec<Song>,
}

fn file() -> PathBuf {
    crate::store::data_dir().join("musica.json")
}

/// Las carátulas propias van aparte: la carpeta de las de Spotify se recorta sola.
fn covers() -> PathBuf {
    crate::store::data_dir().join("musica")
}

pub fn cover_file(url: &str) -> Option<PathBuf> {
    let name = url.strip_prefix(COVER)?;
    name.bytes().all(|b| b.is_ascii_hexdigit()).then(|| covers().join(format!("{name}.jpg")))
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Guarda una carátula y devuelve cómo pedirla.
fn keep(jpeg: &[u8]) -> Option<String> {
    let url = format!("{COVER}{:016x}", hash(jpeg));
    std::fs::create_dir_all(covers()).ok()?;
    let path = cover_file(&url)?;
    if !path.is_file() {
        std::fs::write(path, jpeg).ok()?;
    }
    Some(url)
}

/// Lee un archivo. Nada si no es música que se pueda abrir.
pub fn read(path: &Path) -> Option<Song> {
    let info = archivos::info(path)?;
    let cover = info.cover.as_deref().and_then(Photo::parse).and_then(|p| keep(&p)).unwrap_or_default();
    // El mismo archivo tiene siempre el mismo nombre, y no se suma dos veces.
    let uri = format!("{OWN}{:016x}", hash(path.to_string_lossy().to_lowercase().as_bytes()));
    let track = Track { uri, name: info.name, artists: info.artists, album: info.album, cover, ms: info.ms, ..Track::default() };
    Some(Song { path: path.to_owned(), track })
}

/// Los archivos de música de una carpeta y de las que tiene adentro.
pub fn within(folder: &Path) -> Vec<PathBuf> {
    let (mut out, mut left) = (Vec::new(), vec![(folder.to_owned(), 0)]);
    while let Some((folder, deep)) = left.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && deep < 8 {
                left.push((entry.path(), deep + 1));
            } else if kind.is_file() && archivos::known(&entry.path()) && out.len() < MOST {
                out.push(entry.path());
            }
        }
    }
    out.sort();
    out
}

impl Music {
    pub fn load() -> Self {
        let Ok(bytes) = std::fs::read(file()) else { return Self::default() };
        Self::parse(&bytes).unwrap_or_else(|| {
            // Dañado: se aparta en vez de pisarlo, por si se puede rescatar.
            let _ = std::fs::rename(file(), file().with_extension("roto"));
            Self::default()
        })
    }

    pub fn save(&self) -> std::io::Result<()> {
        crate::store::write(&file(), &self.encode())
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        let song = |v: &Value| {
            let track = crate::etiquetas::track_from(v);
            Some(Song { path: v["archivo"].as_str()?.into(), track }).filter(|s| is_own(&s.track.uri))
        };
        Some(Self { all: v["canciones"].as_array()?.iter().filter_map(song).collect() })
    }

    fn encode(&self) -> Vec<u8> {
        let all: Vec<Value> = self
            .all
            .iter()
            .map(|s| {
                let mut v = crate::etiquetas::track_json(&s.track);
                v["archivo"] = s.path.to_string_lossy().into();
                v
            })
            .collect();
        json!({ "canciones": all }).to_string().into_bytes()
    }

    /// Suma las que no estaban. Devuelve cuántas.
    pub fn add(&mut self, new: Vec<Song>) -> usize {
        let before = self.all.len();
        for song in new {
            if self.all.iter().all(|s| s.track.uri != song.track.uri) {
                self.all.push(song);
            }
        }
        let key = |s: &Song| (s.track.artists.to_lowercase(), s.track.album.to_lowercase(), s.path.clone());
        self.all.sort_by_cached_key(key);
        self.all.len() - before
    }

    /// Las saca de Fluify. Los archivos no se tocan.
    pub fn remove(&mut self, uris: &[String]) {
        let gone: Vec<Song> = self.all.extract_if(.., |s| uris.contains(&s.track.uri)).collect();
        for song in gone {
            self.forget_cover(&song.track.cover);
        }
    }

    pub fn paint(&mut self, uri: &str, jpeg: &[u8]) -> Option<String> {
        let url = keep(jpeg)?;
        let song = self.all.iter_mut().find(|s| s.track.uri == uri)?;
        let old = std::mem::replace(&mut song.track.cover, url.clone());
        if old != url {
            self.forget_cover(&old);
        }
        Some(url)
    }

    /// Borra una carátula que ya no usa ninguna.
    fn forget_cover(&self, url: &str) {
        if let Some(path) = cover_file(url).filter(|_| self.all.iter().all(|s| s.track.cover != url)) {
            let _ = std::fs::remove_file(path);
        }
    }

    pub fn path(&self, uri: &str) -> Option<PathBuf> {
        self.all.iter().find(|s| s.track.uri == uri).map(|s| s.path.clone())
    }

    pub fn tracks(&self) -> Vec<Track> {
        self.all.iter().enumerate().map(|(i, s)| Track { pos: i, mark: i, ..s.track.clone() }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, artist: &str) -> Song {
        let track = Track { uri: format!("{OWN}{id}"), name: id.into(), artists: artist.into(), ms: 5, ..Track::default() };
        Song { path: format!("C:\\música\\{id}.mp3").into(), track }
    }

    #[test]
    fn se_guarda_y_no_se_repite() {
        let mut m = Music::default();
        assert_eq!(m.add(vec![song("a", "Zeta"), song("b", "Alfa"), song("a", "Zeta")]), 2);
        assert_eq!(m.add(vec![song("b", "Alfa")]), 0);
        assert_eq!(m.all[0].track.name, "b");
        assert_eq!(Music::parse(&m.encode()).unwrap().all, m.all);
        m.remove(&["local:b".into()]);
        assert_eq!(m.path("local:b"), None);
        assert_eq!(m.all.len(), 1);
    }

    #[test]
    fn una_caratula_no_sale_de_su_carpeta() {
        assert!(cover_file("archivo:00ff").is_some());
        assert_eq!(cover_file("archivo:../cuenta"), None);
        assert_eq!(cover_file("https://x"), None);
    }
}
