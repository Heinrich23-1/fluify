//! Buscar adentro de una lista ya cargada, sin importar mayúsculas ni acentos.

use crate::api::Track;

pub fn plain(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Lugares de las canciones que tienen todas las palabras, en el nombre, los artistas o el álbum.
pub fn sift(tracks: &[Track], query: &str) -> Vec<usize> {
    let query = plain(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let has = |t: &Track| {
        let all = plain(&format!("{} {} {}", t.name, t.artists, t.album));
        words.iter().all(|w| all.contains(w))
    };
    tracks.iter().enumerate().filter(|(_, t)| has(t)).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encuentra_sin_acentos_y_en_cualquier_orden() {
        let t = |name: &str, artists: &str| Track { name: name.into(), artists: artists.into(), ..Track::default() };
        let all = [t("Corazón", "Los Ñires"), t("Marea", "Corazones"), t("Otra", "Nadie")];
        assert_eq!(sift(&all, "corazon"), [0, 1]);
        assert_eq!(sift(&all, " NIRES cora"), [0]);
        assert_eq!(sift(&all, "").len(), 3);
        assert!(sift(&all, "zzz").is_empty());
    }
}
