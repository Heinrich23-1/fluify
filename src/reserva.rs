//! Lo que Spotify ya contestó sobre un artista, guardado por un rato. Cada cuenta de
//! desarrollador tiene un límite de pedidos, y así volver a una página no los gasta.

use crate::hora;
use serde_json::{Value, json};
use std::path::PathBuf;

const DAY: i64 = 86_400;
/// Hasta cuándo sirve sin volver a preguntar.
const FRESH: i64 = DAY;
/// Pasada la semana se borra. Antes sirve si Spotify no contesta.
const KEPT: i64 = 7 * DAY;

fn folder() -> PathBuf {
    crate::store::bulky_dir().join("respuestas")
}

fn file(path: &str) -> PathBuf {
    folder().join(crate::covers::name(path))
}

/// Lo guardado de un pedido, si sigue sirviendo. `late` acepta también lo de esta semana.
pub fn read(path: &str, late: bool) -> Option<Value> {
    let bytes = std::fs::read(file(path)).ok()?;
    pick(serde_json::from_slice(&bytes).ok()?, path, late, hora::now())
}

fn pick(mut kept: Value, path: &str, late: bool, now: i64) -> Option<Value> {
    let age = now - kept["cuando"].as_i64()?;
    let most = if late { KEPT } else { FRESH };
    (kept["pedido"] == path && (0..most).contains(&age)).then(|| kept["respuesta"].take())
}

pub fn save(path: &str, answer: &Value) {
    let kept = json!({"pedido": path, "cuando": hora::now(), "respuesta": answer});
    // Si no se puede guardar, la próxima vez se vuelve a pedir.
    let _ = std::fs::create_dir_all(folder());
    let _ = crate::store::write(&file(path), kept.to_string().as_bytes());
}

/// Borra lo que ya no sirve.
pub fn tidy() {
    for entry in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
        if old.is_some_and(|age| age.as_secs() as i64 > KEPT) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn forget() {
    let _ = std::fs::remove_dir_all(folder());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_guardado_vence() {
        let kept = json!({"pedido": "/artists/a", "cuando": 1000, "respuesta": {"name": "Ana"}});
        let read = |path: &str, late, now| pick(kept.clone(), path, late, now).map(|v| v["name"].clone());
        assert_eq!(read("/artists/a", false, 1000 + DAY - 1), Some("Ana".into()));
        assert_eq!(read("/artists/a", false, 1000 + DAY), None);
        assert_eq!(read("/artists/a", true, 1000 + 2 * DAY), Some("Ana".into()));
        assert_eq!(read("/artists/a", true, 1000 + 8 * DAY), None);
        assert_eq!(read("/artists/b", true, 1001), None);
    }
}
