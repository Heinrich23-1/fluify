//! Discos y sencillos nuevos de los artistas que sigue la cuenta. Spotify no tiene un
//! pedido para esto: hay que mirar artista por artista, así que se hace despacio y se
//! recuerda un día. Va de a pocos, para no gastar los pedidos que da Spotify.

use crate::idioma::tr;
use crate::api::{Api, Error, Tile};
use crate::hora;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Cuánto vale lo que se miró de un artista.
const FRESH: i64 = DAY;
/// A cuántos artistas se mira por vez.
const BATCH: usize = 30;
const DAY: i64 = 86_400;
/// Hasta cuándo algo cuenta como nuevo.
const RECENT: i64 = 60 * DAY;
/// Pausa entre pedidos, para no agotar los que Spotify le permite a la cuenta.
const PAUSE: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub tile: Tile,
    /// `2026-12-23`.
    pub day: String,
}

/// Lo que se miró de cada artista, y cuándo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News(HashMap<String, (i64, Vec<Release>)>);

fn file() -> PathBuf {
    crate::store::data_dir().join("novedades.json")
}

impl News {
    pub fn load() -> Self {
        std::fs::read(file()).ok().and_then(|b| Self::parse(&b)).unwrap_or_default()
    }

    pub fn save(&self) {
        // Si no se puede guardar, la próxima vez se vuelve a mirar.
        let _ = crate::store::write(&file(), &self.encode());
    }

    pub fn forget() {
        let _ = std::fs::remove_file(file());
    }

    fn encode(&self) -> Vec<u8> {
        let artists: serde_json::Map<String, Value> = self
            .0
            .iter()
            .map(|(uri, (at, all))| {
                let all: Vec<Value> = all
                    .iter()
                    .map(|r| json!([r.tile.uri, r.tile.name, r.tile.note, r.tile.cover, r.day]))
                    .collect();
                (uri.clone(), json!({"visto": at, "discos": all}))
            })
            .collect();
        Value::Object(artists).to_string().into_bytes()
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        let release = |r: &Value| {
            let text = |i: usize| r[i].as_str().unwrap_or_default().to_owned();
            Release {
                tile: Tile { uri: text(0), name: text(1), note: text(2), cover: text(3), ..Tile::default() },
                day: text(4),
            }
        };
        let artists = v.as_object()?.iter().map(|(uri, a)| {
            let all = a["discos"].as_array().into_iter().flatten().map(release).collect();
            (uri.clone(), (a["visto"].as_i64().unwrap_or(0), all))
        });
        Some(Self(artists.collect()))
    }

    fn fresh(&self, artist: &str, now: i64) -> bool {
        self.0.get(artist).is_some_and(|a| (0..FRESH).contains(&(now - a.0)))
    }

    /// Lo nuevo, en grupos, de lo más reciente a lo más viejo.
    pub fn groups(&self, now: i64) -> Vec<(&'static str, Vec<Tile>)> {
        let mut all: Vec<(i64, &Release)> = Vec::new();
        for r in self.0.values().flat_map(|a| &a.1) {
            let age = now - hora::parse(&format!("{}T00:00:00", r.day));
            // Un disco entre dos artistas llega dos veces.
            if (-DAY..RECENT).contains(&age) && all.iter().all(|o| o.1.tile.uri != r.tile.uri) {
                all.push((age, r));
            }
        }
        all.sort_by(|a, b| (a.0, &a.1.tile.name).cmp(&(b.0, &b.1.tile.name)));
        let group = |from: i64, to: i64| {
            let tile = |r: &Release| Tile { note: format!("{} · {}", hora::short(&r.day), r.tile.note), ..r.tile.clone() };
            all.iter().filter(|a| (from..to).contains(&a.0)).map(|a| tile(a.1)).collect::<Vec<_>>()
        };
        [(tr("Esta semana"), group(-DAY, 7 * DAY)), (tr("Este mes"), group(7 * DAY, 30 * DAY)), (tr("Hace más de un mes"), group(30 * DAY, RECENT))]
            .into_iter()
            .filter(|g| !g.1.is_empty())
            .collect()
    }

    /// Mira a los artistas que faltan y dice cuántos quedan para otra vez. `tell` recibe el
    /// avance y devuelve si hay que seguir.
    pub fn refresh(&mut self, api: &Api, tell: impl Fn(&Self, usize, usize) -> bool) -> Result<usize, Error> {
        let artists = api.followed()?;
        // De quien se dejó de seguir ya no interesa nada.
        self.0.retain(|uri, _| artists.iter().any(|a| a.uri == *uri));
        let now = hora::now();
        let mut missing: Vec<&Tile> = artists.iter().filter(|a| !self.fresh(&a.uri, now)).collect();
        // Primero los que hace más que no se miran, y antes que nadie los que nunca.
        missing.sort_by_key(|a| self.0.get(&a.uri).map_or(0, |seen| seen.0));
        let left = missing.len().saturating_sub(BATCH);
        missing.truncate(BATCH);
        for (i, artist) in missing.iter().enumerate() {
            if !tell(self, i, missing.len()) {
                return Ok(left);
            }
            let mut found = Vec::new();
            for group in ["album", "single"] {
                match api.releases(&artist.uri, group) {
                    Ok(all) => found.extend(all.into_iter().filter(|r| r.1.len() == 10)),
                    // Un artista que Spotify ya no muestra no corta a los demás.
                    Err(Error::Status(400 | 404, _)) => {}
                    Err(e) => {
                        self.save();
                        return Err(e);
                    }
                }
                std::thread::sleep(PAUSE);
            }
            let edge = now - RECENT - DAY;
            let found = found.into_iter().map(|(tile, day)| Release { tile, day });
            let found = found.filter(|r| hora::parse(&format!("{}T00:00:00", r.day)) > edge).collect();
            self.0.insert(artist.uri.clone(), (now, found));
            if i % 20 == 19 {
                self.save();
            }
        }
        self.save();
        tell(self, missing.len(), missing.len());
        Ok(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrupa_por_fecha_sin_repetir() {
        let r = |uri: &str, day: &str| Release {
            tile: Tile { uri: uri.into(), name: uri.into(), note: "Ana".into(), ..Tile::default() },
            day: day.into(),
        };
        let now = hora::parse("2026-12-23T12:00:00");
        let news = News(HashMap::from([
            ("a".to_owned(), (now, vec![r("1", "2026-12-20"), r("2", "2026-12-01"), r("3", "2020-01-01")])),
            ("b".to_owned(), (now, vec![r("1", "2026-12-20"), r("4", "2026-12-22"), r("5", "2026-11-05"), r("6", "2027-03-01")])),
        ]));
        let seen: Vec<(&str, Vec<String>)> =
            news.groups(now).into_iter().map(|(n, t)| (n, t.into_iter().map(|t| t.uri).collect())).collect();
        assert_eq!(seen, [
            ("Esta semana", vec!["4".to_owned(), "1".to_owned()]),
            ("Este mes", vec!["2".to_owned()]),
            ("Hace más de un mes", vec!["5".to_owned()]),
        ]);
        assert_eq!(news.groups(now)[0].1[0].note, "22/12 · Ana");
        assert_eq!(News::parse(&news.encode()), Some(news.clone()));
        assert!(news.fresh("a", now + 3600) && !news.fresh("a", now + DAY) && !news.fresh("c", now));
    }
}
