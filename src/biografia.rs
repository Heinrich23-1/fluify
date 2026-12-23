//! La biografía de un artista. Spotify no se la pasa a otras apps, así que sale de Wikipedia.
//! Wikidata sabe qué artículo le toca a cada artista de Spotify: así no se confunde con otra
//! persona del mismo nombre. Solo se manda el código del artista.

use crate::api::{base, encode, read_json};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Life {
    /// Un párrafo por renglón.
    pub text: String,
    /// El artículo de donde salió.
    pub page: String,
}

/// Menos que esto no cuenta nada.
const SHORT: usize = 60;

/// Busca en el idioma pedido, y si no hay, en inglés o en español. `Err` si no hubo conexión.
pub fn find(artist: &str, language: &str) -> Result<Option<Life>, ()> {
    let data = base("FLUIFY_WIKI", "https://www.wikidata.org");
    let found = read_json(&format!("{data}/w/api.php?action=query&list=search&format=json&srlimit=1&srsearch={}", encode(&format!("haswbstatement:P1902={artist}")))).ok_or(())?;
    let Some(item) = found["query"]["search"][0]["title"].as_str() else { return Ok(None) };
    let links = read_json(&format!("{data}/w/api.php?action=wbgetentities&props=sitelinks&format=json&ids={}", encode(item))).ok_or(())?;
    for (code, title) in articles(&links["entities"][item]["sitelinks"], language) {
        let wiki = format!("https://{code}.wikipedia.org");
        let site = base("FLUIFY_WIKI", &wiki);
        let v = read_json(&format!("{site}/w/api.php?action=query&prop=extracts&exintro=1&explaintext=1&redirects=1&format=json&formatversion=2&titles={}", encode(&title))).ok_or(())?;
        let text = tidy(v["query"]["pages"][0]["extract"].as_str().unwrap_or_default());
        if text.chars().count() >= SHORT {
            return Ok(Some(Life { text, page: format!("{wiki}/wiki/{}", encode(&title.replace(' ', "_"))) }));
        }
    }
    Ok(None)
}

/// En qué idiomas hay artículo, en el orden en que conviene leerlos.
fn articles(links: &Value, language: &str) -> Vec<(String, String)> {
    let mut codes = vec![language, "en", "es"];
    codes.dedup();
    codes.into_iter().filter_map(|code| Some((code.to_owned(), links[format!("{code}wiki")]["title"].as_str()?.to_owned()))).collect()
}

/// Saca renglones vacíos y los paréntesis que quedan huecos al quitar la pronunciación.
fn tidy(text: &str) -> String {
    let clean = |line: &str| {
        let mut line = line.replace("()", "").replace("( )", "");
        while line.contains("  ") {
            line = line.replace("  ", " ");
        }
        line.replace(" ,", ",").replace(" .", ".").trim().to_owned()
    };
    text.lines().map(clean).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn primero_el_idioma_elegido() {
        let links = json!({"enwiki": {"title": "Ana (singer)"}, "eswiki": {"title": "Ana"}, "eswikiquote": {"title": "x"}});
        let codes = |l: &str| articles(&links, l).into_iter().map(|a| a.0).collect::<Vec<_>>();
        assert_eq!(codes("es"), ["es", "en", "es"]);
        assert_eq!(codes("de"), ["en", "es"]);
        assert!(articles(&json!(null), "es").is_empty());
    }

    #[test]
    fn limpia_los_huecos() {
        assert_eq!(tidy("Ana  ( ) es una banda .\n\n\nDe acá ()."), "Ana es una banda.\nDe acá.");
    }
}
