//! Lo último que sonó, para seguir desde ahí la próxima vez.

use crate::api::{Play, Track};
use crate::etiquetas::{track_from, track_json};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub track: Track,
    pub ms: u64,
    pub what: Play,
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
    }
}
