//! Los textos en otros idiomas. El español es el original: lo que falte traducir queda en español.

use std::collections::HashMap;
use std::sync::RwLock;

/// Código, nombre en su propio idioma y textos.
const ALL: [(&str, &str, &str); 6] = [
    ("es", "Español", ""),
    ("en", "English", include_str!("../idiomas/en.txt")),
    ("pt", "Português", include_str!("../idiomas/pt.txt")),
    ("fr", "Français", include_str!("../idiomas/fr.txt")),
    ("it", "Italiano", include_str!("../idiomas/it.txt")),
    ("de", "Deutsch", include_str!("../idiomas/de.txt")),
];

type Texts = HashMap<&'static str, &'static str>;
static NOW: RwLock<Option<(usize, Texts)>> = RwLock::new(None);

/// Los idiomas para elegir: código y nombre.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    ALL.iter().map(|l| (l.0, l.1))
}

fn read(i: usize) -> Texts {
    ALL[i].2.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).collect()
}

/// Cambia el idioma. Con uno vacío o desconocido se usa el de Windows, y si no está, inglés.
pub fn set(code: &str) {
    let find = |c: &str| ALL.iter().position(|l| c.starts_with(l.0));
    let i = Some(code).filter(|c| !c.is_empty()).and_then(find).or_else(|| find(&crate::sys::language())).unwrap_or(1);
    *NOW.write().unwrap() = Some((i, read(i)));
}

/// El código del idioma en uso.
pub fn now() -> &'static str {
    NOW.read().unwrap().as_ref().map_or("es", |n| ALL[n.0].0)
}

/// El texto en el idioma elegido.
pub fn tr(text: &'static str) -> &'static str {
    NOW.read().unwrap().as_ref().and_then(|n| n.1.get(text).copied()).unwrap_or(text)
}

/// Pone cada valor en el `{}` que le toca. Con `{2}` se puede cambiar el orden al traducir.
pub fn fill(text: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::with_capacity(text.len() + 24);
    let (mut rest, mut nth) = (text, 0);
    while let Some((before, after)) = rest.split_once('{') {
        let Some((which, after)) = after.split_once('}') else { break };
        let at = which.parse::<usize>().map_or(nth, |n| n.saturating_sub(1));
        nth += 1;
        out.push_str(before);
        if let Some(v) = values.get(at) {
            out.push_str(&v.to_string());
        }
        rest = after;
    }
    out + rest
}

/// Como `format!`, pero en el idioma elegido.
#[macro_export]
macro_rules! tf {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::idioma::fill($crate::idioma::tr($text), &[$(&$value as &dyn std::fmt::Display),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los textos que aparecen en el código dentro de `tr("…")`, `tf!("…")` o `genre("…")`.
    fn used() -> Vec<String> {
        let mut out = Vec::new();
        let files = ["src", "src/linux"].into_iter().flat_map(|folder| std::fs::read_dir(folder).unwrap().flatten());
        for file in files.filter(|f| f.path().is_file() && f.file_name() != "idioma.rs") {
            let code = std::fs::read_to_string(file.path()).unwrap();
            // Los nombres de las tarjetas de Explorar se traducen al dibujarlas.
            for start in ["tr(\"", "tf!(\"", "genre(\""] {
                for (at, _) in code.match_indices(start) {
                    let before = code[..at].chars().next_back().unwrap_or(' ');
                    if before.is_alphanumeric() || before == '_' || before == '.' {
                        continue;
                    }
                    let text = &code[at + start.len()..];
                    let mut end = 0;
                    while !text[end..].starts_with('"') {
                        end += if text[end..].starts_with('\\') { 2 } else { text[end..].chars().next().unwrap().len_utf8() };
                    }
                    out.push(text[..end].to_owned());
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn no_falta_traducir_nada() {
        let used = used();
        assert!(used.len() > 200, "{}", used.len());
        let marks = |t: &str| t.matches('{').count();
        for i in 1..ALL.len() {
            let texts = read(i);
            let missing: Vec<&String> = used.iter().filter(|t| !texts.contains_key(t.as_str())).collect();
            assert!(missing.is_empty(), "{}: faltan {missing:#?}", ALL[i].0);
            for (from, to) in &texts {
                assert_eq!(marks(from), marks(to), "{}: {from}", ALL[i].0);
                assert!(used.iter().any(|u| u == from), "{}: sobra {from}", ALL[i].0);
            }
        }
    }

    #[test]
    fn los_valores_van_en_su_lugar() {
        assert_eq!(fill("{} de {}", &[&1, &"dos"]), "1 de dos");
        assert_eq!(fill("{2}: {1}", &[&1, &"dos"]), "dos: 1");
        assert_eq!(fill("nada", &[]), "nada");
    }
}
