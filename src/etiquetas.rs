//! Las etiquetas que inventa el usuario. Se guardan solo en esta PC.

use crate::api::Track;
use serde_json::{Value, json};
use std::path::PathBuf;

/// Letras que entran en un nombre.
pub const LONGEST: usize = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    pub name: String,
    pub tracks: Vec<String>,
    /// Cómo se usa en la mezcla: con ella, sin ella, o no cuenta.
    pub pick: Pick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    #[default]
    Off,
    With,
    Without,
}

#[derive(Default)]
pub struct Tags {
    pub all: Vec<Tag>,
    /// Los datos de cada canción etiquetada, una sola vez.
    tracks: Vec<Track>,
    /// La canción tiene que llevar todas las elegidas, y no solo alguna.
    pub every: bool,
}

fn file() -> PathBuf {
    crate::store::data_dir().join("etiquetas.json")
}

pub fn track_json(t: &Track) -> Value {
    json!({"uri": t.uri, "nombre": t.name, "artistas": t.artists, "album": t.album,
        "album_uri": t.album_uri, "portada": t.cover, "artista": t.artist, "ms": t.ms})
}

pub fn track_from(v: &Value) -> Track {
    let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
    Track {
        uri: text("uri"),
        name: text("nombre"),
        artists: text("artistas"),
        album: text("album"),
        album_uri: text("album_uri"),
        artist: v["artista"][0].as_str().zip(v["artista"][1].as_str()).map(|(u, n)| (u.to_owned(), n.to_owned())),
        cover: text("portada"),
        ms: v["ms"].as_u64().unwrap_or(0),
        ..Track::default()
    }
}

impl Tags {
    pub fn load() -> Self {
        let Ok(bytes) = std::fs::read(file()) else {
            return Self::default();
        };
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
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let all = v["etiquetas"].as_array()?.iter().map(|t| Tag {
            name: text(&t["nombre"]),
            tracks: t["canciones"].as_array().into_iter().flatten().map(text).collect(),
            pick: Pick::Off,
        });
        let tracks = v["canciones"].as_array()?.iter().map(track_from);
        Some(Self { all: all.collect(), tracks: tracks.collect(), every: false })
    }

    fn encode(&self) -> Vec<u8> {
        let all: Vec<Value> = self.all.iter().map(|t| json!({"nombre": t.name, "canciones": t.tracks})).collect();
        let tracks: Vec<Value> = self.tracks.iter().map(track_json).collect();
        json!({"etiquetas": all, "canciones": tracks}).to_string().into_bytes()
    }

    pub fn has(&self, i: usize, uri: &str) -> bool {
        self.all.get(i).is_some_and(|t| t.tracks.iter().any(|u| u == uri))
    }

    pub fn tagged(&self, uri: &str) -> bool {
        self.tracks.iter().any(|t| t.uri == uri)
    }

    /// Crea la etiqueta, o devuelve la que ya tiene ese nombre.
    pub fn add(&mut self, name: &str) -> Option<usize> {
        let name: String = name.trim().chars().take(LONGEST).collect();
        let name = name.trim_end();
        if name.is_empty() {
            return None;
        }
        let same = |t: &Tag| t.name.to_lowercase() == name.to_lowercase();
        if let Some(i) = self.all.iter().position(same) {
            return Some(i);
        }
        self.all.push(Tag { name: name.to_owned(), ..Tag::default() });
        Some(self.all.len() - 1)
    }

    pub fn set(&mut self, i: usize, track: &Track, on: bool) {
        let Some(tag) = self.all.get_mut(i) else { return };
        tag.tracks.retain(|u| *u != track.uri);
        if on {
            tag.tracks.push(track.uri.clone());
            if !self.tagged(&track.uri) {
                self.tracks.push(Track { at: 0, pos: 0, mark: 0, ..track.clone() });
            }
        }
        self.tidy();
    }

    /// Cambió la carátula de una canción propia.
    pub fn repaint(&mut self, uri: &str, cover: &str) {
        for t in self.tracks.iter_mut().filter(|t| t.uri == uri) {
            cover.clone_into(&mut t.cover);
        }
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.all.len() {
            self.all.remove(i);
            self.tidy();
        }
    }

    /// Olvida las canciones que se quedaron sin etiquetas.
    fn tidy(&mut self) {
        let all = &self.all;
        self.tracks.retain(|t| all.iter().any(|tag| tag.tracks.contains(&t.uri)));
    }

    pub fn turn(&mut self, i: usize) {
        if let Some(t) = self.all.get_mut(i) {
            t.pick = match t.pick {
                Pick::Off => Pick::With,
                Pick::With => Pick::Without,
                Pick::Without => Pick::Off,
            };
        }
    }

    /// Las canciones que cumplen con lo elegido, de la última etiquetada a la primera.
    pub fn chosen(&self) -> Vec<Track> {
        let of = |pick: Pick| self.all.iter().filter(move |t| t.pick == pick);
        let picked = of(Pick::With).count();
        self.tracks
            .iter()
            .rev()
            .filter(|t| {
                let hits = of(Pick::With).filter(|tag| tag.tracks.contains(&t.uri)).count();
                let enough = if self.every { hits == picked } else { hits > 0 || picked == 0 };
                enough && !of(Pick::Without).any(|tag| tag.tracks.contains(&t.uri))
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(uri: &str) -> Track {
        Track { uri: uri.into(), name: format!("Canción {uri}"), ms: 5, ..Track::default() }
    }

    fn uris(t: &Tags) -> Vec<String> {
        t.chosen().into_iter().map(|t| t.uri).collect()
    }

    #[test]
    fn combina_etiquetas() {
        let mut t = Tags::default();
        let gym = t.add(" Gym ").unwrap();
        let night = t.add("Noche").unwrap();
        assert_eq!(t.add("gym"), Some(gym));
        assert_eq!(t.add("  "), None);
        for uri in ["1", "2"] {
            t.set(gym, &track(uri), true);
        }
        for uri in ["2", "3"] {
            t.set(night, &track(uri), true);
        }
        assert_eq!(uris(&t), ["3", "2", "1"]);
        t.turn(gym);
        assert_eq!(uris(&t), ["2", "1"]);
        t.turn(night);
        assert_eq!(uris(&t), ["3", "2", "1"]);
        t.every = true;
        assert_eq!(uris(&t), ["2"]);
        t.turn(night);
        assert_eq!(uris(&t), ["1"]);

        let again = Tags::parse(&t.encode()).unwrap();
        assert_eq!(again.tracks, t.tracks);
        assert!(again.has(night, "3") && !again.has(gym, "3"));

        t.remove(night);
        assert!(!t.tagged("3") && t.tagged("2"));
        t.set(gym, &track("2"), false);
        assert!(!t.tagged("2"));
        assert!(Tags::parse(b"{").is_none());
    }
}
