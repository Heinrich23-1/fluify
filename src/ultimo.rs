//! Lo último que sonó, para seguir desde ahí la próxima vez.

use crate::api::{Play, Track};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub track: Track,
    pub ms: u64,
    pub what: Play,
}

/// Una canción, como se la guarda en los archivos de Fluify.
pub fn track_json(t: &Track) -> Value {
    json!({"uri": t.uri, "nombre": t.name, "artistas": t.artists, "album": t.album,
        "album_uri": t.album_uri, "portada": t.cover, "artista": t.artist, "artistas_uri": t.crew, "ms": t.ms})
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
        crew: v["artistas_uri"].as_array().into_iter().flatten()
            .map(|a| Some((a[0].as_str()?.to_owned(), a[1].as_str()?.to_owned())))
            .collect::<Option<_>>().unwrap_or_default(),
        cover: text("portada"),
        ms: v["ms"].as_u64().unwrap_or(0),
        ..Track::default()
    }
}

fn file() -> PathBuf {
    crate::store::data_dir().join("ultimo.json")
}

impl Last {
    pub fn load() -> Option<Self> {
        Self::parse(&std::fs::read(file()).ok()?)
    }

    pub fn save(&self) {
        // Si no se puede guardar, la próxima vez simplemente no hay nada que retomar.
        let _ = crate::store::write(&file(), &self.encode());
    }

    /// Si es esta misma canción y no se sabe de qué lista salió: ahí el reproductor sabe más.
    pub fn alone(&self, uri: &str) -> bool {
        self.track.uri == uri && matches!(&self.what, Play::Tracks(all) if all.len() < 2)
    }

    pub fn forget() {
        let _ = std::fs::remove_file(file());
    }

    fn encode(&self) -> Vec<u8> {
        let what = match &self.what {
            Play::Context { uri, .. } => json!({"lista": uri}),
            Play::Tracks(uris) => json!({"canciones": uris}),
        };
        json!({"cancion": track_json(&self.track), "ms": self.ms, "de": what}).to_string().into_bytes()
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        let track = track_from(&v["cancion"]);
        if track.uri.is_empty() {
            return None;
        }
        let uris = v["de"]["canciones"].as_array().into_iter().flatten().filter_map(|u| u.as_str().map(str::to_owned)).collect();
        let what = match v["de"]["lista"].as_str() {
            Some(uri) => Play::Context { uri: uri.into(), start: None },
            None => Play::Tracks(uris),
        };
        // Si ya estaba terminando, empieza de nuevo.
        let ms = v["ms"].as_u64().filter(|ms| ms + 5000 < track.ms).unwrap_or(0);
        Some(Self { ms, what: what.starting(&track.uri), track })
    }
}

/// De dónde sale `uri`: de lo que se puso en Fluify o, si se puso desde otro dispositivo, de
/// donde dice el reproductor.
pub fn origin(put: Option<&Play>, told: Option<&str>, uri: &str) -> Play {
    let told = told.filter(|c| c.contains(":playlist:") || c.contains(":album:"));
    match (put, told) {
        (Some(Play::Tracks(all)), _) if all.iter().any(|u| u == uri) => Play::Tracks(all.clone()),
        (Some(same @ Play::Context { uri: list, .. }), Some(c)) if list == c => same.clone(),
        (_, Some(c)) => Play::Context { uri: c.to_owned(), start: None },
        (Some(put), None) => put.clone(),
        (None, None) => Play::Tracks(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vuelve_a_la_misma_cancion() {
        let track = Track { uri: "spotify:track:2".into(), name: "Dos".into(), ms: 99_000, ..Track::default() };
        let all = Play::Tracks(["1", "2", "3"].map(|i| format!("spotify:track:{i}")).to_vec());
        let back = Last::parse(&Last { track: track.clone(), ms: 77, what: all }.encode()).unwrap();
        assert_eq!((back.ms, &back.track), (77, &track));
        assert_eq!(back.what, Play::Tracks(vec!["spotify:track:2".into(), "spotify:track:3".into()]));
        let album = Play::Context { uri: "spotify:album:9".into(), start: None };
        let back = Last::parse(&Last { track: track.clone(), ms: 0, what: album }.encode()).unwrap();
        assert_eq!(back.what, Play::Context { uri: "spotify:album:9".into(), start: Some(track.uri.clone()) });
        // Lo que suena no estaba en esas canciones: queda solo ella.
        let other = Last { track, ms: 0, what: Play::Tracks(vec!["spotify:track:8".into()]) };
        assert_eq!(Last::parse(&other.encode()).unwrap().what, Play::Tracks(vec!["spotify:track:2".into()]));
        assert_eq!(Last::parse(b"{}"), None);
        // Sin lista manda el reproductor, si es la misma canción.
        let solo = Last::parse(&other.encode()).unwrap();
        assert!(solo.alone("spotify:track:2") && !solo.alone("spotify:track:3"));
        assert!(!back.alone("spotify:track:2"));
    }

    #[test]
    fn lo_puesto_en_el_celular_conserva_su_playlist() {
        let list = |uri: &str| Play::Context { uri: uri.into(), start: None };
        let loose = Play::Tracks(vec!["t1".into(), "t2".into()]);
        assert_eq!(origin(None, Some("spotify:playlist:b"), "t9"), list("spotify:playlist:b"));
        assert_eq!(origin(Some(&list("spotify:playlist:a")), Some("spotify:playlist:b"), "t9"), list("spotify:playlist:b"));
        assert_eq!(origin(Some(&loose), Some("spotify:playlist:b"), "t9"), list("spotify:playlist:b"));
        assert_eq!(origin(Some(&loose), Some("spotify:playlist:b"), "t2"), loose);
        assert_eq!(origin(Some(&list("spotify:playlist:a")), Some("spotify:user:x:collection"), "t9"), list("spotify:playlist:a"));
        assert_eq!(origin(None, None, "t9"), Play::Tracks(Vec::new()));
    }
}
