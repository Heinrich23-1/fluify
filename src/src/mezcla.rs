//! El aleatorio de Fluify: sin el mismo artista dos veces seguidas y sin lo que ya sonó hoy.

use crate::api::Track;
use std::collections::{HashMap, HashSet};

pub fn random(below: usize) -> usize {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    (u64::from_le_bytes(bytes) % below.max(1) as u64) as usize
}

pub fn shuffle<T>(all: &mut [T]) {
    for i in (1..all.len()).rev() {
        all.swap(i, random(i + 1));
    }
}

fn artist(t: &Track) -> &str {
    t.artists.split(", ").next().unwrap_or_default()
}

/// Hasta `most` canciones en el orden nuevo, y cuántas quedaron afuera por haber sonado hoy.
pub fn arrange(mut tracks: Vec<Track>, heard: &HashSet<String>, most: usize) -> (Vec<Track>, usize) {
    let mut seen = HashSet::new();
    tracks.retain(|t| seen.insert(t.uri.clone()));
    let fresh = tracks.iter().filter(|t| !heard.contains(&t.uri)).count();
    let mut left_out = 0;
    // Si casi todo sonó hoy, es mejor repetir que quedarse sin música.
    if fresh >= 5.min(tracks.len()) {
        left_out = tracks.len() - fresh;
        tracks.retain(|t| !heard.contains(&t.uri));
    }
    shuffle(&mut tracks);
    tracks.truncate(most);
    (spread(tracks), left_out)
}

/// Separa las canciones de un mismo artista. Solo quedan dos juntas si no hay otra forma.
fn spread(mut left: Vec<Track>) -> Vec<Track> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for t in &left {
        *counts.entry(artist(t).to_owned()).or_default() += 1;
    }
    let mut out: Vec<Track> = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let last = out.last().map(|t| artist(t).to_owned());
        // Un artista con más de la mitad de lo que falta tiene que ir ahora, o al final se junta.
        let heavy = counts.iter().find(|(_, n)| **n * 2 > left.len()).map(|(a, _)| a.clone());
        let ok = |t: &Track| Some(artist(t)) != last.as_deref();
        let at = left
            .iter()
            .position(|t| ok(t) && heavy.as_deref().is_none_or(|h| h == artist(t)))
            .or_else(|| left.iter().position(ok))
            .unwrap_or(0);
        let t = left.remove(at);
        if let Some(n) = counts.get_mut(artist(&t)) {
            *n -= 1;
        }
        out.push(t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(uri: &str, artists: &str) -> Track {
        Track { uri: uri.into(), artists: artists.into(), ..Track::default() }
    }

    #[test]
    fn no_junta_al_mismo_artista_si_se_puede_evitar() {
        for _ in 0..300 {
            let mut all: Vec<Track> = (0..10).map(|i| track(&format!("a{i}"), "Ana, Beto")).collect();
            all.extend((0..5).map(|i| track(&format!("b{i}"), "Beto")));
            all.extend((0..4).map(|i| track(&format!("c{i}"), "Caro")));
            let (out, _) = arrange(all, &HashSet::new(), 100);
            assert_eq!(out.len(), 19);
            assert!(out.windows(2).all(|w| artist(&w[0]) != artist(&w[1])));
        }
    }

    #[test]
    fn deja_afuera_lo_de_hoy_salvo_que_no_quede_nada() {
        let all: Vec<Track> = (0..8).map(|i| track(&format!("t{i}"), &format!("x{i}"))).collect();
        let heard = HashSet::from(["t1".to_owned(), "t2".to_owned()]);
        let (out, left_out) = arrange(all.clone(), &heard, 100);
        assert_eq!((out.len(), left_out), (6, 2));
        assert!(out.iter().all(|t| !heard.contains(&t.uri)));
        let everything = all.iter().map(|t| t.uri.clone()).collect();
        assert_eq!(arrange(all.clone(), &everything, 100).0.len(), 8);
        // Repetidas en la lista: van una sola vez.
        let twice = [all.clone(), all].concat();
        assert_eq!(arrange(twice, &HashSet::new(), 5).0.len(), 5);
        assert!(arrange(Vec::new(), &HashSet::new(), 5).0.is_empty());
    }
}
