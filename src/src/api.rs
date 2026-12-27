//! Web API de Spotify: biblioteca, búsqueda y elegir qué suena.

use crate::idioma::tr;
use crate::tf;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use ureq::Agent;

#[derive(Debug, Clone)]
pub enum Error {
    /// La sesión venció o se revocó: hay que volver a entrar.
    LoggedOut,
    Status(u16, String),
    /// Se terminaron los pedidos que Spotify le permite a la cuenta, hasta esa hora.
    Limit(i64),
    Net,
    Other(String),
}

impl Error {
    /// Para `map_err`: el detalle técnico no le sirve a quien usa la app.
    pub fn net(_: impl std::fmt::Display) -> Self {
        Self::Net
    }
}

impl Error {
    /// La cuenta entró antes de que Fluify pidiera este permiso.
    pub fn lacks_permission(&self) -> bool {
        matches!(self, Self::Status(401 | 403, m) if m.to_lowercase().contains("scope"))
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LoggedOut => f.write_str(tr("Tu sesión venció. Inicia sesión otra vez.")),
            Self::Limit(until) if *until - crate::hora::now() < 90 => f.write_str(tr("Spotify pidió esperar un poco. Inténtalo de nuevo en un rato.")),
            Self::Limit(until) => f.write_str(&tf!("Spotify limita los pedidos de cada cuenta, y los tuyos se terminaron por ahora. Vuelven {}.", crate::hora::until(*until))),
            Self::Status(403, m) => f.write_str(&tf!("Spotify no lo permite: {}", m)),
            Self::Status(404, _) => f.write_str(tr("Spotify no encontró eso.")),
            Self::Status(code, m) => f.write_str(&tf!("Spotify respondió con un error ({}): {}", code, m)),
            Self::Net => f.write_str(tr("No pude conectarme con Spotify. Revisa tu internet.")),
            Self::Other(m) => f.write_str(m),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    /// Permisos que dio la cuenta. Vacío si Spotify no los dice.
    pub scopes: String,
    pub expires: Instant,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub uri: String,
    pub name: String,
    pub artists: String,
    pub album: String,
    pub album_uri: String,
    /// Uri y nombre del artista principal.
    pub artist: Option<(String, String)>,
    /// Uri y nombre de cada artista. Vacío si de alguno no se sabe.
    pub crew: Vec<(String, String)>,
    pub cover: String,
    pub ms: u64,
    /// Cuándo sonó, en segundos desde 1970. Cero si no viene al caso.
    pub at: i64,
    /// Cuándo se agregó a la lista o a Me gusta. Cero si no se sabe.
    pub added: i64,
    /// Lugar que ocupa en su lista de Spotify, que cuenta también las que no se pueden mostrar.
    pub pos: usize,
    /// Distingue dos veces la misma canción en una lista. Lo pone quien la muestra.
    pub mark: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tile {
    pub uri: String,
    pub name: String,
    pub note: String,
    pub cover: String,
    /// Id de quien hizo la lista.
    pub owner: String,
    /// Lista colaborativa: la puede cambiar cualquiera de los invitados.
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Recent,
    Liked,
    Playlists,
    Albums,
    /// Uri de una lista, un álbum o un artista.
    Item(String),
    Search(String),
    /// Lo más escuchado: el último mes, seis meses o un año. El 3 es el historial.
    Stats(u8),
    /// La cuenta: lo más escuchado y los artistas que sigue.
    Profile,
    /// Discos nuevos de los artistas que sigue: los junta `novedades`.
    News,
    /// Las tarjetas de géneros.
    Explore,
    /// Lo que se escuchó en Fluify.
    Diary,
    /// Lo que hay adentro de una.
    Genre(usize),
    /// La música propia, que está en esta PC.
    Own,
}

#[derive(Debug, Default)]
pub struct Page {
    pub tiles: Vec<Tile>,
    pub tracks: Vec<Track>,
    pub next: Option<usize>,
    /// Cuántas hay en total, si Spotify lo dice.
    pub total: usize,
    /// Grupos con título, para las páginas que juntan varias cosas.
    pub groups: Vec<(&'static str, Vec<Tile>)>,
    /// Una parte quedó afuera porque falta un permiso.
    pub partial: bool,
    pub about: Option<About>,
    /// Listas y álbumes de donde salió lo último que sonó, y cuándo.
    pub played: Vec<(String, i64)>,
}

/// Lo que Spotify deja contar de un artista.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct About {
    pub photo: String,
    pub genres: Vec<String>,
    pub albums: usize,
    pub singles: usize,
    /// Año del disco más viejo.
    pub first: String,
    /// Lo último que sacó, y cuándo.
    pub last: Option<(Tile, String)>,
    /// Por qué falta una parte, si Spotify puso un límite.
    pub limit: String,
}

/// Lo que Spotify cuenta de la cuenta.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub photo: String,
}

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into()
    })
}

pub fn base(_variable: &str, real: &str) -> String {
    #[cfg(feature = "simulado")]
    if let Ok(url) = std::env::var(_variable) {
        return url;
    }
    real.to_owned()
}

fn api_url() -> String {
    base("FLUIFY_API", "https://api.spotify.com/v1")
}

pub fn accounts_url() -> String {
    base("FLUIFY_CUENTAS", "https://accounts.spotify.com")
}

pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn exchange(client_id: &str, code: &str, verifier: &str, redirect: &str) -> Result<Tokens> {
    token(
        &[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect),
        ],
        "",
    )
}

fn token(form: &[(&str, &str)], old_refresh: &str) -> Result<Tokens> {
    let mut response = agent()
        .post(format!("{}/api/token", accounts_url()))
        .send_form(form.iter().copied())
        .map_err(Error::net)?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().map_err(Error::net)?;
    let v: Value = serde_json::from_str(&body).unwrap_or_default();
    if status != 200 {
        return Err(match v["error"].as_str() {
            Some("invalid_grant") => Error::LoggedOut,
            Some("invalid_client") => Error::Other(
                tr("Spotify no reconoce ese Client ID. Cópialo de nuevo desde tu panel.").into(),
            ),
            _ => Error::Status(status, text(&v["error_description"])),
        });
    }
    let refresh = match text(&v["refresh_token"]) {
        r if r.is_empty() => old_refresh.to_owned(),
        r => r,
    };
    // Un minuto de margen, para no usar un permiso que vence en el camino.
    let life = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60);
    Ok(Tokens {
        access: text(&v["access_token"]),
        refresh,
        scopes: text(&v["scope"]),
        expires: Instant::now() + Duration::from_secs(life),
    })
}

/// Lee datos públicos de otro sitio. Nada si no contestó bien.
pub fn read_json(url: &str) -> Option<Value> {
    let agent_name = concat!("Fluify/", env!("CARGO_PKG_VERSION"));
    let mut response = agent().get(url).header("User-Agent", agent_name).call().ok()?;
    if response.status() != 200 {
        return None;
    }
    let bytes = response.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Como `read_json`, pero distingue "no hay" (`None`) de "no contestó" (`Err`).
pub fn ask_json(url: &str) -> std::result::Result<Option<Value>, ()> {
    let agent_name = concat!("Fluify/", env!("CARGO_PKG_VERSION"));
    let mut response = agent().get(url).header("User-Agent", agent_name).call().map_err(|_| ())?;
    match response.status().as_u16() {
        200 => {
            let bytes = response.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().map_err(|_| ())?;
            serde_json::from_slice(&bytes).map(Some).map_err(|_| ())
        }
        404 => Ok(None),
        _ => Err(()),
    }
}

/// Descarga una carátula. Solo por HTTPS y con un tope de tamaño.
pub fn download(url: &str) -> Option<Vec<u8>> {
    if !(url.starts_with("https://") || cfg!(feature = "simulado")) {
        return None;
    }
    let mut response = agent().get(url).call().ok()?;
    if response.status() != 200 {
        return None;
    }
    response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()
        .ok()
}

pub struct Api {
    client_id: String,
    tokens: Mutex<Tokens>,
    /// Spotify cambia a veces el permiso de renovación, y hay que guardarlo.
    on_refresh: Box<dyn Fn(&str) + Send + Sync>,
    /// Qué pedidos cortó Spotify, y hasta cuándo. Insistir antes no sirve.
    limits: Mutex<HashMap<String, i64>>,
    names: Mutex<HashMap<String, String>>,
}

impl Api {
    pub fn new(
        client_id: String,
        tokens: Tokens,
        on_refresh: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        Self {
            client_id,
            tokens: Mutex::new(tokens),
            on_refresh: Box::new(on_refresh),
            limits: Mutex::default(),
            names: Mutex::default(),
        }
    }

    fn access(&self, rejected: Option<&str>) -> Result<String> {
        let mut t = self.tokens.lock().unwrap();
        // Si otro hilo ya lo renovó, sirve el nuevo.
        let stale = rejected.is_some_and(|old| old == t.access);
        if stale || t.access.is_empty() || Instant::now() >= t.expires {
            let new = token(
                &[
                    ("grant_type", "refresh_token"),
                    ("client_id", &self.client_id),
                    ("refresh_token", &t.refresh),
                ],
                &t.refresh,
            )?;
            if new.refresh != t.refresh {
                (self.on_refresh)(&new.refresh);
            }
            *t = new;
        }
        Ok(t.access.clone())
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let family = family(method, path);
        if let Some(until) = self.limits.lock().unwrap().get(&family).copied().filter(|at| *at > crate::hora::now()) {
            return Err(Error::Limit(until));
        }
        let mut access = self.access(None)?;
        let mut retried = false;
        loop {
            let (status, wait, reply) = self.send(method, path, body, &access)?;
            match status {
                200..=299 => return Ok(serde_json::from_str(&reply).unwrap_or_default()),
                401 if !retried => access = self.access(Some(&access))?,
                429 if !retried && wait <= 5 => std::thread::sleep(Duration::from_secs(wait)),
                401 => return Err(Error::LoggedOut),
                429 => {
                    let until = crate::hora::now() + wait.clamp(1, 3 * 86_400) as i64;
                    self.limits.lock().unwrap().insert(family, until);
                    return Err(Error::Limit(until));
                }
                _ => {
                    let v: Value = serde_json::from_str(&reply).unwrap_or_default();
                    return Err(Error::Status(status, text(&v["error"]["message"])));
                }
            }
            retried = true;
        }
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        access: &str,
    ) -> Result<(u16, u64, String)> {
        let url = format!("{}{path}", api_url());
        let bearer = format!("Bearer {access}");
        let response = match (method, body) {
            ("GET", _) => agent().get(url).header("Authorization", bearer).call(),
            ("DELETE", Some(v)) => agent()
                .delete(url)
                .header("Authorization", bearer)
                .header("Content-Type", "application/json")
                .force_send_body()
                .send(v.to_string()),
            ("POST", _) => agent()
                .post(url)
                .header("Authorization", bearer)
                .header("Content-Type", "application/json")
                .send(body.map(Value::to_string).unwrap_or_default()),
            ("DELETE", _) => agent().delete(url).header("Authorization", bearer).call(),
            // Las imágenes van sueltas, en base64.
            (_, Some(Value::String(image))) => agent()
                .put(url)
                .header("Authorization", bearer)
                .header("Content-Type", "image/jpeg")
                .send(image.as_str()),
            (_, Some(v)) => agent()
                .put(url)
                .header("Authorization", bearer)
                .header("Content-Type", "application/json")
                .send(v.to_string()),
            (_, None) => agent()
                .put(url)
                .header("Authorization", bearer)
                .send_empty(),
        };
        let mut response = response.map_err(Error::net)?;
        let wait = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok()?.parse().ok())
            .unwrap_or(1);
        let status = response.status().as_u16();
        let reply = response.body_mut().read_to_string().map_err(Error::net)?;
        Ok((status, wait, reply))
    }

    pub fn profile(&self) -> Result<Profile> {
        let v = self.call("GET", "/me", None)?;
        Ok(Profile { id: text(&v["id"]), name: text(&v["display_name"]), photo: cover(&v["images"]) })
    }

    /// Corta antes de pedir algo que la cuenta todavía no permitió.
    fn needs(&self, scope: &str) -> Result<()> {
        self.access(None)?;
        let t = self.tokens.lock().unwrap();
        if t.scopes.is_empty() || t.scopes.split(' ').any(|s| s == scope) {
            return Ok(());
        }
        Err(Error::Status(403, format!("Insufficient client scope: {scope}")))
    }

    /// Los artistas que sigue la cuenta, por nombre.
    pub fn followed(&self) -> Result<Vec<Tile>> {
        self.needs("user-follow-read")?;
        let mut all: Vec<Tile> = Vec::new();
        let mut after = String::new();
        // De a cincuenta. Con doscientos alcanza para mirarlos.
        for _ in 0..4 {
            let v = self.call("GET", &format!("/me/following?type=artist&limit=50{after}"), None)?;
            let v = &v["artists"];
            all.extend(items(v).iter().filter_map(tile));
            match v["cursors"]["after"].as_str() {
                Some(last) => after = format!("&after={}", encode(last)),
                None => break,
            }
        }
        all.sort_by_key(|t| t.name.to_lowercase());
        Ok(all)
    }

    /// Cambia la imagen de una lista por un JPEG.
    pub fn picture(&self, list: &str, jpeg: &[u8]) -> Result<()> {
        use base64::Engine;
        self.needs("ugc-image-upload")?;
        let path = list_path(list)?.replace("/items", "/images");
        let body = Value::String(base64::engine::general_purpose::STANDARD.encode(jpeg));
        self.call("PUT", &path, Some(&body)).map(drop)
    }

    /// Crea una lista privada y la devuelve.
    pub fn create_list(&self, name: &str) -> Result<Tile> {
        let v = self.call("POST", "/me/playlists", Some(&json!({"name": name, "public": false})))?;
        tile(&v).ok_or_else(|| Error::Other(tr("Spotify no devolvió la playlist nueva.").into()))
    }

    pub fn rename_list(&self, list: &str, name: &str) -> Result<()> {
        let path = list_path(list)?;
        self.call("PUT", path.trim_end_matches("/items"), Some(&json!({"name": name}))).map(drop)
    }

    /// Spotify no borra listas: las saca de la biblioteca, que es lo que hace su app.
    pub fn drop_list(&self, list: &str) -> Result<()> {
        list_path(list)?;
        self.call("DELETE", &format!("/me/library?uris={}", encode(list)), None).map(drop)
    }

    /// Spotify acepta hasta cien canciones por pedido.
    pub fn add_to_list(&self, list: &str, uris: &[String]) -> Result<()> {
        let path = list_path(list)?;
        for some in uris.chunks(100) {
            self.call("POST", &path, Some(&json!({"uris": some})))?;
        }
        Ok(())
    }

    pub fn remove_from_list(&self, list: &str, uris: &[String]) -> Result<()> {
        let path = list_path(list)?;
        for some in uris.chunks(100) {
            let items: Vec<Value> = some.iter().map(|uri| json!({"uri": uri})).collect();
            self.call("DELETE", &path, Some(&json!({"items": items})))?;
        }
        Ok(())
    }

    /// Todo lo que hay en una lista, con lo justo para reconocer cada canción.
    pub fn inside(&self, list: &str) -> Result<Vec<Track>> {
        const FIELDS: &str = "uri,name,duration_ms,artists(uri,name),album(name)";
        let path = list_path(list)?;
        let (mut all, mut offset) = (Vec::new(), 0);
        loop {
            let v = self.call("GET", &format!("{path}?limit=100&offset={offset}&fields=next,items(item({FIELDS}),track({FIELDS}))"), None)?;
            all.extend(items(&v).iter().filter_map(|i| track(&i["item"], None).or_else(|| track(&i["track"], None))));
            match next(&v, offset) {
                Some(n) if n > offset => offset = n,
                _ => return Ok(all),
            }
        }
    }

    /// Varias personas agregan canciones ahí, y una es `me`. Spotify marca como colaborativas solo
    /// las que se abrieron a cualquiera: de las que son por invitación no avisa.
    pub fn joint(&self, list: &str, me: &str) -> Result<bool> {
        let v = self.call("GET", &format!("{}?limit=100&fields=items(added_by(id))", list_path(list)?), None)?;
        Ok(items(&v).iter().any(|i| i["added_by"]["id"] == me))
    }

    /// Quita canciones y deja en `tracks` cada lugar donde estaban, buscando desde `from`.
    pub fn take_out(&self, list: &str, tracks: &mut Vec<Track>, mut from: Option<usize>) -> Result<()> {
        let mut uris: Vec<String> = tracks.iter().map(|t| t.uri.clone()).collect();
        uris.sort();
        uris.dedup();
        if from == Some(0) {
            tracks.clear();
        }
        while let Some(offset) = from {
            let page = self.page(&Source::Item(list.to_owned()), offset)?;
            tracks.extend(page.tracks.into_iter().filter(|t| uris.contains(&t.uri)));
            from = page.next.filter(|n| *n > offset);
        }
        tracks.sort_by_key(|t| t.pos);
        self.remove_from_list(list, &uris)
    }

    /// Vuelve a poner canciones en los lugares que tenían. Van ordenadas por lugar.
    pub fn put_back(&self, list: &str, tracks: &[Track]) -> Result<()> {
        let path = list_path(list)?;
        for run in tracks.chunk_by(|a, b| a.pos + 1 == b.pos) {
            for some in run.chunks(100) {
                let uris: Vec<&str> = some.iter().map(|t| t.uri.as_str()).collect();
                self.call("POST", &path, Some(&json!({"uris": uris, "position": some[0].pos})))?;
            }
        }
        Ok(())
    }

    /// Cambia de lugar tramos de una lista, uno atrás del otro.
    pub fn move_in_list(&self, list: &str, moves: &[Move]) -> Result<()> {
        let path = list_path(list)?;
        for m in moves {
            let body = json!({"range_start": m.start, "range_length": m.count, "insert_before": m.before});
            self.call("PUT", &path, Some(&body))?;
        }
        Ok(())
    }

    /// Discos o sencillos de un artista, con su fecha de salida.
    pub fn releases(&self, artist: &str, group: &str) -> Result<Vec<(Tile, String)>> {
        let Some(("artist", id)) = split(artist) else { return Ok(Vec::new()) };
        let v = self.kept(&discography(id, group, 0))?;
        Ok(items(&v).iter().filter_map(|a| Some((tile(a)?, text(&a["release_date"])))).collect())
    }

    /// Una página de resultados a partir de `offset`.
    pub fn page(&self, source: &Source, offset: usize) -> Result<Page> {
        let get = |path: String| self.call("GET", &path, None);
        match source {
            Source::Recent => {
                let v = get("/me/player/recently-played?limit=50".into())?;
                let mut tracks: Vec<Track> = Vec::new();
                for t in items(&v).iter().filter_map(|i| track(&i["track"], None)) {
                    if !tracks.iter().any(|seen| seen.uri == t.uri) {
                        tracks.push(t);
                    }
                }
                let from = |i: &Value| Some((i["context"]["uri"].as_str()?.to_owned(), crate::hora::parse(i["played_at"].as_str()?)));
                Ok(Page {
                    tracks,
                    played: items(&v).iter().filter_map(from).collect(),
                    ..Page::default()
                })
            }
            Source::News | Source::Own | Source::Explore | Source::Diary => Ok(Page::default()),
            Source::Genre(nth) => crate::explorar::page(self, *nth, offset),
            Source::Stats(3) => {
                let v = get("/me/player/recently-played?limit=50".into())?;
                let played = |i: &Value| {
                    let at = crate::hora::parse(i["played_at"].as_str().unwrap_or_default());
                    track(&i["track"], None).map(|t| Track { at, ..t })
                };
                Ok(Page { tracks: items(&v).iter().filter_map(played).collect(), ..Page::default() })
            }
            Source::Stats(range) => {
                let range = ["short_term", "medium_term", "long_term"][usize::from(*range).min(2)];
                let artists = get(format!("/me/top/artists?limit=10&time_range={range}"))?;
                let tracks = get(format!("/me/top/tracks?limit=50&time_range={range}"))?;
                let ranked = |(i, t): (usize, Tile)| Tile { note: tf!("Puesto {}", i + 1), ..t };
                Ok(Page {
                    tiles: items(&artists).iter().filter_map(tile).enumerate().map(ranked).collect(),
                    tracks: items(&tracks).iter().filter_map(|t| track(t, None)).collect(),
                    ..Page::default()
                })
            }
            Source::Profile => {
                let mut page = Page::default();
                let top = self.page(&Source::Stats(0), 0).map(|p| {
                    page.tracks = p.tracks.into_iter().take(10).collect();
                    p.tiles
                });
                // Cada parte tiene su permiso: si falta uno, se ve lo demás.
                for (title, found) in [(tr("Artistas que más escuchas"), top), (tr("Artistas que sigues"), self.followed())] {
                    match found {
                        Ok(tiles) if tiles.is_empty() => {}
                        Ok(tiles) => page.groups.push((title, tiles)),
                        Err(e) if e.lacks_permission() => page.partial = true,
                        Err(e) => return Err(e),
                    }
                }
                Ok(page)
            }
            Source::Liked => {
                let v = get(format!("/me/tracks?limit=50&offset={offset}"))?;
                Ok(tracks_page(&v, offset, None, |i| &i["track"]))
            }
            Source::Playlists => {
                let v = get(format!("/me/playlists?limit=50&offset={offset}"))?;
                Ok(tiles_page(&v, offset, |i| i))
            }
            Source::Albums => {
                let v = get(format!("/me/albums?limit=50&offset={offset}"))?;
                Ok(tiles_page(&v, offset, |i| &i["album"]))
            }
            Source::Item(uri) => {
                let (kind, id) = split(uri)
                    .ok_or_else(|| Error::Other(tr("No reconozco ese enlace de Spotify.").into()))?;
                match kind {
                    "playlist" => {
                        let v = get(format!("/playlists/{id}/items?limit=50&offset={offset}"))?;
                        // La API llamaba `track` a este campo y ahora lo llama `item`.
                        Ok(tracks_page(&v, offset, None, |i| {
                            if i["item"].is_object() {
                                &i["item"]
                            } else {
                                &i["track"]
                            }
                        }))
                    }
                    "album" => {
                        // La primera página viene dentro del álbum, con su carátula.
                        let album = get(format!("/albums/{id}"))?;
                        if offset == 0 {
                            return Ok(tracks_page(&album["tracks"], 0, Some(&album), |i| i));
                        }
                        let v = get(format!("/albums/{id}/tracks?limit=50&offset={offset}"))?;
                        Ok(tracks_page(&v, offset, Some(&album), |i| i))
                    }
                    "artist" => match offset {
                        0 => self.artist(uri, id),
                        // Primero van los álbumes, después los sencillos y al final los recopilatorios.
                        FOUND.. => self.albums_found(uri, offset),
                        COMPILED.. => {
                            let v = self.kept(&discography(id, "compilation", offset - COMPILED))?;
                            Ok(Page { tiles: dated(&v), next: next(&v, offset), ..Page::default() })
                        }
                        SINGLES.. => {
                            let v = self.kept(&discography(id, "single", offset - SINGLES))?;
                            Ok(Page { tiles: dated(&v), next: next(&v, offset).or(Some(COMPILED)), ..Page::default() })
                        }
                        _ => {
                            let v = self.kept(&discography(id, "album", offset))?;
                            Ok(Page { tiles: dated(&v), next: next(&v, offset).or(Some(SINGLES)), ..Page::default() })
                        }
                    },
                    _ => Err(Error::Other(tr("Fluify todavía no muestra ese contenido.").into())),
                }
            }
            Source::Search(query) => {
                // Diez por tipo es el máximo que Spotify permite a las apps personales.
                let v = get(format!(
                    "/search?type=track,artist,album,playlist&limit=10&offset={offset}&q={}",
                    encode(query)
                ))?;
                let tracks = items(&v["tracks"])
                    .iter()
                    .filter_map(|t| track(t, None))
                    .collect();
                let mut tiles = Vec::new();
                if offset == 0 {
                    for (kind, most) in [("artists", 3), ("albums", 5), ("playlists", 4)] {
                        tiles.extend(items(&v[kind]).iter().filter_map(tile).take(most));
                    }
                }
                Ok(Page {
                    tiles,
                    tracks,
                    next: next(&v["tracks"], offset),
                    ..Page::default()
                })
            }
        }
    }

    /// La foto de un artista, o nada si no llega.
    pub fn photo(&self, id: &str) -> String {
        self.kept(&format!("/artists/{id}")).map(|v| cover(&v["images"])).unwrap_or_default()
    }

    /// La página de un artista. Son cinco pedidos como mucho, y quedan guardados. Lo que
    /// falle queda afuera, y si es por el límite de Spotify la página lo dice.
    fn artist(&self, uri: &str, id: &str) -> Result<Page> {
        let who = self.kept(&format!("/artists/{id}"));
        let name = who.as_ref().ok().map(|v| text(&v["name"])).filter(|n| !n.is_empty());
        let name = name.or_else(|| self.names.lock().unwrap().get(uri).cloned());
        let (discs, singles, found) = std::thread::scope(|s| {
            let discs = s.spawn(|| self.kept(&discography(id, "album", 0)));
            let singles = s.spawn(|| self.kept(&discography(id, "single", 0)));
            // Spotify ya no da las más escuchadas de un artista: se buscan por su nombre. Los
            // discos de la búsqueda sirven si los otros no llegan.
            let found = name.map(|n| self.kept(&format!("/search?type=track,album&limit=10&q={}", encode(&format!("artist:\"{n}\"")))));
            let take = |r: std::thread::Result<Result<Value>>| r.unwrap_or(Err(Error::Net));
            (take(discs.join()), take(singles.join()), found.unwrap_or(Ok(Value::Null)))
        });
        let limit = [&who, &discs, &singles, &found].into_iter().find_map(|r| match r {
            Err(e @ Error::Limit(_)) => Some(e.to_string()),
            _ => None,
        });
        if let (Err(_), Err(_), None) = (&discs, &singles, &limit) {
            return Err(discs.unwrap_err());
        }
        let has = |v: &Value| *v != Value::Null;
        let [who, discs, singles, found] = [who, discs, singles, found].map(|r| r.unwrap_or(Value::Null));
        let count = |v: &Value| v["total"].as_u64().unwrap_or(0) as usize;
        let date = |v: &Value| text(&v["release_date"]);
        // Vienen del más nuevo al más viejo: el primero que sacó está en la última página.
        let oldest = match count(&discs) {
            n if n > 10 => self.kept(&discography(id, "album", n - 1)).unwrap_or(Value::Null),
            _ => discs.clone(),
        };
        let first = items(&oldest).iter().map(date).filter(|d| d.len() >= 4).min().unwrap_or_default();
        let last = items(&discs).iter().chain(items(&singles)).max_by_key(|v| date(v));
        let about = About {
            photo: cover(&who["images"]),
            genres: who["genres"].as_array().into_iter().flatten().map(text).take(3).collect(),
            albums: count(&discs),
            singles: count(&singles),
            first: first.get(..4).unwrap_or_default().to_owned(),
            last: last.and_then(|v| Some((tile(v)?, date(v)))),
            limit: limit.unwrap_or_default(),
        };
        let mine = |v: &&Value| by(v, uri);
        let tracks = items(&found["tracks"]).iter().filter(mine).filter_map(|t| track(t, None)).collect();
        let mut page = Page { tracks, about: Some(about), ..Page::default() };
        if has(&discs) {
            page.tiles = dated(&discs);
            page.next = next(&discs, 0);
        }
        if page.next.is_none() && has(&singles) {
            page.tiles.extend(dated(&singles));
            page.next = next(&singles, SINGLES).or(Some(COMPILED));
        }
        if !has(&discs) || !has(&singles) {
            // El límite sigue puesto, pero el buscador va por otro lado.
            page.next = Some(FOUND);
        }
        if !has(&discs) && !has(&singles) {
            page.tiles = items(&found["albums"]).iter().filter(mine).filter_map(|v| Some(Tile { note: release(v), ..tile(v)? })).collect();
        }
        Ok(page)
    }

    /// Los discos de un artista que da el buscador, que se cuenta aparte de la discografía.
    fn albums_found(&self, artist: &str, offset: usize) -> Result<Page> {
        let Some(name) = self.names.lock().unwrap().get(artist).cloned() else { return Ok(Page::default()) };
        let from = offset - FOUND;
        let v = self.kept(&format!("/search?type=album&limit=10&offset={from}&q={}", encode(&name)))?;
        let tiles: Vec<Tile> = items(&v["albums"]).iter().filter(|v| by(v, artist)).filter_map(|v| Some(Tile { note: release(v), ..tile(v)? })).collect();
        // Cuando ya no aparece ninguno suyo, lo que sigue es de otros.
        let more = !tiles.is_empty() && from < 90;
        Ok(Page { next: next(&v["albums"], offset).filter(|_| more), tiles, ..Page::default() })
    }

    /// Las canciones de un artista en estos discos. Si algo falla devuelve lo que juntó, y por qué.
    pub fn songs_in(&self, artist: &str, albums: &[String]) -> (Vec<Track>, Option<Error>) {
        let mut all = Vec::new();
        for uri in albums {
            let Some(("album", id)) = split(uri) else { continue };
            let album = match self.kept(&format!("/albums/{id}")) {
                Ok(v) => v,
                Err(e) => return (all, Some(e)),
            };
            all.extend(items(&album["tracks"]).iter().filter(|v| by(v, artist)).filter_map(|v| track(v, Some(&album))));
        }
        (all, None)
    }

    /// Un pedido que se recuerda por un día. Si Spotify no contesta, sirve lo de esta semana.
    pub fn kept(&self, path: &str) -> Result<Value> {
        if let Some(v) = crate::reserva::read(path, false) {
            return Ok(v);
        }
        match self.call("GET", path, None) {
            Ok(v) => {
                crate::reserva::save(path, &v);
                Ok(v)
            }
            Err(e @ (Error::Limit(_) | Error::Net)) => crate::reserva::read(path, true).ok_or(e),
            Err(e) => Err(e),
        }
    }

    /// Cómo se llama un artista, para poder buscarlo si su página no llega.
    pub fn call_it(&self, uri: &str, name: &str) {
        self.names.lock().unwrap().insert(uri.to_owned(), name.to_owned());
    }

    /// Canciones de toda la lista, salteadas si es muy larga, para poder mezclarla.
    pub fn sample(&self, source: &Source) -> Result<Vec<Track>> {
        let first = self.page(source, 0)?;
        let mut tracks = first.tracks;
        let mut offsets: Vec<usize> = match first.next {
            // Las páginas de un artista traen discos, no canciones.
            Some(size) if first.total > size => (size..first.total).step_by(size.max(1)).collect(),
            _ => Vec::new(),
        };
        crate::mezcla::shuffle(&mut offsets);
        offsets.truncate(5);
        std::thread::scope(|s| {
            let asked: Vec<_> = offsets.iter().map(|at| s.spawn(|| self.page(source, *at))).collect();
            for page in asked.into_iter().filter_map(|a| a.join().ok()) {
                tracks.extend(page.map(|p| p.tracks).unwrap_or_default());
            }
        });
        Ok(tracks)
    }

    /// Cuáles están en Me gusta, en el mismo orden. Hasta 40 por pedido.
    pub fn are_liked(&self, uris: &[String]) -> Result<Vec<bool>> {
        let mut all = Vec::new();
        for some in uris.chunks(40) {
            let list = encode(&some.join(","));
            let v = self.call("GET", &format!("/me/library/contains?uris={list}"), None)?;
            all.extend((0..some.len()).map(|i| v[i].as_bool().unwrap_or(false)));
        }
        Ok(all)
    }

    /// Sigue a un artista o guarda un álbum, o deja de hacerlo.
    pub fn keep(&self, uri: &str, on: bool) -> Result<()> {
        if uri.starts_with("spotify:artist:") {
            self.needs("user-follow-modify")?;
        }
        self.set_liked(&[uri.to_owned()], on)
    }

    pub fn set_liked(&self, uris: &[String], liked: bool) -> Result<()> {
        let method = if liked { "PUT" } else { "DELETE" };
        for some in uris.chunks(40) {
            self.call(method, &format!("/me/library?uris={}", encode(&some.join(","))), None)?;
        }
        Ok(())
    }

    /// Id con el que Spotify conoce a nuestro reproductor.
    pub fn device(&self, name: &str) -> Result<Option<String>> {
        Ok(self.devices()?.into_iter().find(|d| d.name == name).map(|d| d.id))
    }

    /// Dónde puede sonar la música de la cuenta ahora mismo.
    pub fn devices(&self) -> Result<Vec<Device>> {
        let v = self.call("GET", "/me/player/devices", None)?;
        Ok(v["devices"].as_array().into_iter().flatten().filter_map(device).collect())
    }

    /// Lleva la música a otro dispositivo. Con `play` en falso queda como estaba.
    pub fn transfer(&self, id: &str, play: bool) -> Result<()> {
        self.call("PUT", "/me/player", Some(&json!({"device_ids": [id], "play": play}))).map(drop)
    }

    /// Lo que suena en la cuenta, en el dispositivo que sea. `None` si no hay nada.
    pub fn playback(&self) -> Result<Option<Playback>> {
        let v = self.call("GET", "/me/player", None)?;
        if !v["device"].is_object() {
            return Ok(None);
        }
        // Los que no se dejan manejar a veces vienen sin código.
        let named = || Device { name: text(&v["device"]["name"]), kind: text(&v["device"]["type"]), active: true, closed: true, ..Device::default() };
        let device = device(&v["device"]).unwrap_or_else(named);
        Ok(Some(Playback {
            device,
            track: track(&v["item"], None),
            playing: v["is_playing"] == true,
            ms: v["progress_ms"].as_u64().unwrap_or(0),
            shuffle: v["shuffle_state"] == true,
            repeat: text(&v["repeat_state"]),
        }))
    }

    /// Imagen para una lista que no tiene, o que no se puede bajar: las tapas de sus primeras
    /// canciones y, si Spotify no las deja ver, la que muestra en sus enlaces.
    pub fn face(&self, list: &str) -> Option<String> {
        let mut covers: Vec<String> = Vec::new();
        if let Ok(page) = self.page(&Source::Item(list.to_owned()), 0) {
            for t in page.tracks.into_iter().filter(|t| !t.cover.is_empty()) {
                if covers.len() < 4 && !covers.contains(&t.cover) {
                    covers.push(t.cover);
                }
            }
        }
        match covers.len() {
            0 => {
                let url = format!("{}/oembed?url={}", base("FLUIFY_ENLACES", "https://open.spotify.com"), encode(&web_link(list)));
                Some(text(&read_json(&url)?["thumbnail_url"])).filter(|u| !u.is_empty())
            }
            4 => Some(format!("{}{}", crate::covers::QUILT, covers.join("|"))),
            _ => covers.into_iter().next(),
        }
    }

    /// Una canción sola, por si el reproductor no contó todo de ella.
    pub fn track(&self, uri: &str) -> Result<Option<Track>> {
        let id = uri.rsplit(':').next().unwrap_or_default();
        Ok(track(&self.call("GET", &format!("/tracks/{id}"), None)?, None))
    }

    /// Lo que sigue en el dispositivo que suena.
    pub fn upcoming(&self) -> Result<Vec<Track>> {
        let v = self.call("GET", "/me/player/queue", None)?;
        Ok(v["queue"].as_array().into_iter().flatten().filter_map(|t| track(t, None)).collect())
    }

    /// Una orden para el dispositivo que suena: `pause`, `next`, `volume?volume_percent=40`…
    pub fn command(&self, method: &str, order: &str) -> Result<()> {
        self.call(method, &format!("/me/player/{order}"), None).map(drop)
    }

    pub fn play(&self, device: &str, what: &Play, from_ms: u64) -> Result<()> {
        let mut path = String::from("/me/player/play");
        if !device.is_empty() {
            path += &format!("?device_id={}", encode(device));
        }
        let mut body = what.body();
        if from_ms > 0 {
            body["position_ms"] = json!(from_ms);
        }
        self.call("PUT", &path, Some(&body)).map(drop)
    }
}

/// Un lugar donde puede sonar la música: esta PC, un teléfono, un parlante…
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// `Computer`, `Smartphone`, `Speaker`, `TV`…
    pub kind: String,
    pub active: bool,
    /// Spotify no deja manejarlo desde otras apps.
    pub closed: bool,
    pub volume: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Playback {
    pub device: Device,
    pub track: Option<Track>,
    pub playing: bool,
    pub ms: u64,
    pub shuffle: bool,
    pub repeat: String,
}

/// Un tramo de una lista que va a quedar adelante de la canción que está en `before`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub start: usize,
    pub count: usize,
    pub before: usize,
}

impl Move {
    /// Dónde queda la canción que estaba en `pos`.
    pub fn apply(&self, pos: usize) -> usize {
        let end = self.start + self.count;
        if (self.start..end).contains(&pos) {
            let first = if self.before > self.start { self.before - self.count } else { self.before };
            first + pos - self.start
        } else if (end..self.before).contains(&pos) {
            pos - self.count
        } else if (self.before..self.start).contains(&pos) {
            pos + self.count
        } else {
            pos
        }
    }
}

/// Los pasos para llevar unas posiciones, en orden, adelante de `to`.
pub fn moves(picked: &[usize], mut to: usize) -> Vec<Move> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &p in picked {
        match runs.last_mut() {
            Some((start, count)) if *start + *count == p => *count += 1,
            _ => runs.push((p, 1)),
        }
    }
    // Soltar en el medio de un tramo elegido es dejarlo donde está.
    if let Some((start, _)) = runs.iter().find(|(s, n)| *s < to && to < s + n) {
        to = *start;
    }
    let mut out = Vec::new();
    // Lo que ya salió de más arriba corre a lo que sigue.
    let (mut gone, mut before) = (0, to);
    for (start, count) in runs {
        let step = if start < to {
            gone += count;
            Move { start: start + count - gone, count, before }
        } else {
            before += count;
            Move { start, count, before: before - count }
        };
        if step.before != step.start && step.before != step.start + step.count {
            out.push(step);
        }
    }
    out
}

fn device(v: &Value) -> Option<Device> {
    Some(Device {
        id: v["id"].as_str().filter(|id| !id.is_empty())?.to_owned(),
        name: text(&v["name"]),
        kind: text(&v["type"]),
        active: v["is_active"] == true,
        closed: v["is_restricted"] == true,
        volume: v["volume_percent"].as_u64().map(|n| n.min(100) as u8),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Play {
    /// Una lista o un álbum, empezando por una canción concreta si se indica.
    Context { uri: String, start: Option<String> },
    /// Canciones sueltas, en este orden.
    Tracks(Vec<String>),
}

impl Play {
    /// Lo mismo, pero empezando por `uri`.
    pub fn starting(self, uri: &str) -> Self {
        match self {
            Self::Context { uri: list, .. } => Self::Context { uri: list, start: Some(uri.to_owned()) },
            Self::Tracks(uris) => match uris.iter().position(|u| u == uri) {
                Some(i) => Self::Tracks(uris[i..].to_vec()),
                None => Self::Tracks(vec![uri.to_owned()]),
            },
        }
    }

    fn body(&self) -> Value {
        match self {
            Self::Context { uri, start: None } => json!({ "context_uri": uri }),
            Self::Context {
                uri,
                start: Some(start),
            } => json!({ "context_uri": uri, "offset": { "uri": start } }),
            Self::Tracks(uris) => json!({ "uris": uris }),
        }
    }

    /// Lo que se le puede pedir a Soloist sin pasar por la Web API.
    pub fn fallback(&self) -> Option<&str> {
        match self {
            Self::Context { uri, start } => Some(start.as_deref().unwrap_or(uri)),
            Self::Tracks(uris) => uris.first().map(String::as_str),
        }
    }
}

/// `spotify:album:ID` → (`album`, `ID`). El id va en una ruta, así que se valida.
pub fn split(uri: &str) -> Option<(&str, &str)> {
    let mut parts = uri.strip_prefix("spotify:")?.split(':');
    let (kind, id) = (parts.next()?, parts.next()?);
    let clean = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric());
    (parts.next().is_none() && clean(kind) && clean(id)).then_some((kind, id))
}

/// Página de Spotify donde se ve ese contenido.
pub fn web_link(uri: &str) -> String {
    match split(uri) {
        Some((kind, id)) => format!("https://open.spotify.com/{kind}/{id}"),
        None => "https://open.spotify.com".into(),
    }
}

fn list_path(uri: &str) -> Result<String> {
    match split(uri) {
        Some(("playlist", id)) => Ok(format!("/playlists/{id}/items")),
        _ => Err(Error::Other(tr("Eso no es una playlist.").into())),
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

pub fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], Vec::as_slice)
}

/// Desde este lugar, una página de un artista trae los sencillos.
const SINGLES: usize = 1_000_000;
/// Desde este, los recopilatorios.
const COMPILED: usize = 2_000_000;
/// Desde este, los discos que da el buscador, para cuando Spotify no entrega la discografía.
const FOUND: usize = 3_000_000;

/// Ese artista está entre los que firman.
fn by(v: &Value, artist: &str) -> bool {
    v["artists"].as_array().into_iter().flatten().any(|a| a["uri"] == artist)
}

/// Los discos de un artista. Diez es el máximo que Spotify permite a las apps personales.
fn discography(id: &str, group: &str, offset: usize) -> String {
    format!("/artists/{id}/albums?include_groups={group}&limit=10&offset={offset}")
}

/// Los discos con su año.
fn dated(v: &Value) -> Vec<Tile> {
    items(v).iter().filter_map(|v| Some(Tile { note: release(v), ..tile(v)? })).collect()
}

/// Los pedidos parecidos comparten límite: `GET artists/*/albums`.
fn family(method: &str, path: &str) -> String {
    let path = path.split('?').next().unwrap_or_default();
    let mut parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    if parts.len() > 1 && parts[0] != "me" {
        parts[1] = "*";
    }
    format!("{method} {}", parts.join("/"))
}

pub fn next(v: &Value, offset: usize) -> Option<usize> {
    v["next"].is_string().then(|| offset + items(v).len())
}

fn names(v: &Value) -> String {
    let all: Vec<&str> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["name"].as_str())
        .collect();
    all.join(", ")
}

/// Imagen mediana, unos 300 píxeles. Spotify las manda de mayor a menor.
fn cover(images: &Value) -> String {
    let list = images.as_array().map_or(&[][..], Vec::as_slice);
    let fits = |i: &&Value| i["width"].as_u64().is_some_and(|w| w >= 200);
    text(&list.iter().rfind(fits).or(list.first()).unwrap_or(&Value::Null)["url"])
}

pub fn track(v: &Value, album: Option<&Value>) -> Option<Track> {
    let uri = v["uri"].as_str()?.to_owned();
    let album = album.unwrap_or(&v["album"]);
    let artists = match names(&v["artists"]) {
        a if a.is_empty() => text(&v["show"]["name"]),
        a => a,
    };
    Some(Track {
        uri,
        name: text(&v["name"]),
        artists,
        album: text(&album["name"]),
        album_uri: text(&album["uri"]),
        artist: first_artist(&v["artists"][0]),
        crew: items_of(&v["artists"]).iter().map(first_artist).collect::<Option<_>>().unwrap_or_default(),
        cover: match cover(&album["images"]) {
            c if c.is_empty() => cover(&v["images"]),
            c => c,
        },
        ms: v["duration_ms"].as_u64().unwrap_or(0),
        at: 0,
        ..Track::default()
    })
}

/// "Álbum de 2021".
fn release(v: &Value) -> String {
    let year = v["release_date"].as_str().and_then(|d| d.get(..4));
    match (v["album_type"].as_str(), year) {
        (Some("single"), Some(year)) => tf!("Sencillo de {}", year),
        (Some("single"), None) => tr("Sencillo").to_owned(),
        (Some("compilation"), Some(year)) => tf!("Recopilación de {}", year),
        (Some("compilation"), None) => tr("Recopilación").to_owned(),
        (_, Some(year)) => tf!("Álbum de {}", year),
        (_, None) => tr("Álbum").to_owned(),
    }
}

fn items_of(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub fn first_artist(v: &Value) -> Option<(String, String)> {
    Some((v["uri"].as_str()?.to_owned(), v["name"].as_str()?.to_owned()))
}

pub fn tile(v: &Value) -> Option<Tile> {
    let uri = v["uri"].as_str()?.to_owned();
    let note = match split(&uri).map(|(kind, _)| kind) {
        Some("album") => names(&v["artists"]),
        Some("artist") => tr("Artista").into(),
        _ => match text(&v["owner"]["display_name"]) {
            owner if owner.is_empty() => tr("Playlist").into(),
            owner => tf!("Playlist de {}", owner),
        },
    };
    Some(Tile {
        uri,
        name: text(&v["name"]),
        note,
        cover: cover(&v["images"]),
        owner: text(&v["owner"]["id"]),
        shared: v["collaborative"] == true,
    })
}

fn tracks_page<'a>(
    v: &'a Value,
    offset: usize,
    album: Option<&Value>,
    pick: impl Fn(&'a Value) -> &'a Value,
) -> Page {
    Page {
        tracks: items(v)
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some(Track { pos: offset + i, added: crate::hora::parse(v["added_at"].as_str().unwrap_or_default()).max(0), ..track(pick(v), album)? }))
            .collect(),
        next: next(v, offset),
        total: v["total"].as_u64().unwrap_or(0) as usize,
        ..Page::default()
    }
}

fn tiles_page<'a>(v: &'a Value, offset: usize, pick: impl Fn(&'a Value) -> &'a Value) -> Page {
    Page {
        tiles: items(v).iter().filter_map(|i| tile(pick(i))).collect(),
        next: next(v, offset),
        ..Page::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_pedidos_parecidos_comparten_limite() {
        let albums = family("GET", &discography("4aaw", "album", 10));
        assert_eq!(albums, "GET artists/*/albums");
        assert_eq!(albums, family("GET", &discography("7bbx", "single", 0)));
        assert_eq!(family("GET", "/search?q=a/b"), "GET search");
        assert_eq!(family("PUT", "/me/player"), "PUT me/player");
    }

    #[test]
    fn las_uris_raras_no_llegan_a_una_ruta() {
        assert_eq!(split("spotify:album:4aaw"), Some(("album", "4aaw")));
        assert_eq!(split("spotify:album:../me"), None);
        assert_eq!(split("spotify:user:x:playlist:y"), None);
        assert_eq!(web_link("spotify:track:abc"), "https://open.spotify.com/track/abc");
    }

    #[test]
    fn ordenar_una_lista_da_lo_mismo_que_mover_a_mano() {
        // Todas las selecciones y todos los destinos de una lista de seis.
        for bits in 1u32..64 {
            let picked: Vec<usize> = (0..6).filter(|i| bits >> i & 1 == 1).collect();
            for to in 0..=6 {
                let steps = moves(&picked, to);
                let mut list: Vec<usize> = (0..6).collect();
                for m in &steps {
                    // Lo que hace Spotify con cada pedido.
                    let block: Vec<usize> = list.drain(m.start..m.start + m.count).collect();
                    let at = if m.before > m.start { m.before - m.count } else { m.before };
                    list.splice(at..at, block);
                }
                let rest = |r: std::ops::Range<usize>| r.filter(|i| !picked.contains(i));
                let wanted: Vec<usize> = rest(0..to).chain(picked.iter().copied()).chain(rest(to..6)).collect();
                assert_eq!(list, wanted, "{picked:?} a {to}");
                for (at, i) in list.iter().enumerate() {
                    assert_eq!(steps.iter().fold(*i, |p, m| m.apply(p)), at);
                }
            }
        }
        assert!(moves(&[2, 3], 3).is_empty());
        assert_eq!(moves(&[0, 1, 2], 5).len(), 1);
    }

    #[test]
    fn lee_canciones_y_salta_las_que_ya_no_existen() {
        let v = json!({"next": "x", "items": [
            {"item": {"uri": "spotify:track:1", "name": "Uno", "duration_ms": 1000,
                "artists": [{"name": "A"}, {"name": "B"}],
                "album": {"name": "Disco", "images": [
                    {"url": "g", "width": 640}, {"url": "m", "width": 300}, {"url": "c", "width": 64}]}}},
            {"item": null}
        ]});
        let page = tracks_page(&v, 50, None, |i| &i["item"]);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].artists, "A, B");
        assert_eq!(page.tracks[0].cover, "m");
        // Cuenta también la que falta: si no, la página siguiente repetiría una.
        assert_eq!(page.next, Some(52));
    }

    #[test]
    fn arma_los_pedidos_de_reproduccion() {
        let play = Play::Context {
            uri: "spotify:album:1".into(),
            start: Some("spotify:track:2".into()),
        };
        assert_eq!(play.body()["offset"]["uri"], "spotify:track:2");
        assert_eq!(play.fallback(), Some("spotify:track:2"));
        assert_eq!(encode("a b:ñ"), "a%20b%3A%C3%B1");
    }
}
