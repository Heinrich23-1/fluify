//! Web API de Spotify: biblioteca, búsqueda y elegir qué suena.

use crate::idioma::tr;
use crate::tf;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use ureq::Agent;

#[derive(Debug, Clone)]
pub enum Error {
    /// La sesión venció o se revocó: hay que volver a entrar.
    LoggedOut,
    Status(u16, String),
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
            Self::LoggedOut => f.write_str("Tu sesión venció. Inicia sesión otra vez."),
            Self::Status(429, _) => {
                f.write_str("Spotify pidió esperar un poco. Inténtalo de nuevo en un rato.")
            }
            Self::Status(403, m) => f.write_str(&tf!("Spotify no lo permite: {}", m)),
            Self::Status(404, _) => f.write_str("Spotify no encontró eso."),
            Self::Status(code, m) => f.write_str(&tf!("Spotify respondió con un error ({}): {}", code, m)),
            Self::Net => f.write_str("No pude conectarme con Spotify. Revisa tu internet."),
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
    pub cover: String,
    pub ms: u64,
    /// Cuándo sonó, en segundos desde 1970. Cero si no viene al caso.
    pub at: i64,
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
    /// Lo que se eligió en Etiquetas: no se le pide a Spotify.
    Tags,
    /// Lo más escuchado: el último mes, seis meses o un año. El 3 es el historial.
    Stats(u8),
    /// La cuenta: lo más escuchado y los artistas que sigue.
    Profile,
    /// Discos nuevos de los artistas que sigue: los junta `novedades`.
    News,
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

fn base(_variable: &str, real: &str) -> String {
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
        let mut access = self.access(None)?;
        let mut retried = false;
        loop {
            let (status, wait, reply) = self.send(method, path, body, &access)?;
            match status {
                200..=299 => return Ok(serde_json::from_str(&reply).unwrap_or_default()),
                401 if !retried => access = self.access(Some(&access))?,
                429 if !retried && wait <= 5 => std::thread::sleep(Duration::from_secs(wait)),
                401 => return Err(Error::LoggedOut),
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
        tile(&v).ok_or_else(|| Error::Other(tr("Spotify no devolvió la lista nueva.").into()))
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

    /// Todo lo que hay en una lista, solo los uris.
    pub fn inside(&self, list: &str) -> Result<Vec<String>> {
        let path = list_path(list)?;
        let (mut all, mut offset) = (Vec::new(), 0);
        loop {
            let v = self.call("GET", &format!("{path}?limit=100&offset={offset}&fields=next,items(item(uri),track(uri))"), None)?;
            let uri = |i: &Value| i["item"]["uri"].as_str().or(i["track"]["uri"].as_str()).map(str::to_owned);
            all.extend(items(&v).iter().filter_map(uri));
            match next(&v, offset) {
                Some(n) if n > offset => offset = n,
                _ => return Ok(all),
            }
        }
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
        // Diez es el máximo que Spotify permite a las apps personales.
        let v = self.call("GET", &format!("/artists/{id}/albums?include_groups={group}&limit=10"), None)?;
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
                Ok(Page {
                    tracks,
                    ..Page::default()
                })
            }
            Source::Tags | Source::News | Source::Own => Ok(Page::default()),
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
                    "artist" => {
                        let v = get(format!("/artists/{id}/albums?include_groups=album,single&limit=10&offset={offset}"))?;
                        let mut page = tiles_page(&v, offset, |i| i);
                        page.tiles = items(&v).iter().filter_map(|v| Some(Tile { note: release(v), ..tile(v)? })).collect();
                        if offset == 0 {
                            let (about, tracks) = self.about(uri, id);
                            (page.about, page.tracks) = (Some(about), tracks);
                        }
                        Ok(page)
                    }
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

    /// Los datos de un artista y algunas de sus canciones. Lo que falle queda afuera.
    fn about(&self, uri: &str, id: &str) -> (About, Vec<Track>) {
        let get = |path: String| self.call("GET", &path, None);
        let albums = |group: &str, from: usize| get(format!("/artists/{id}/albums?include_groups={group}&limit=10&offset={from}"));
        let who = get(format!("/artists/{id}")).unwrap_or(Value::Null);
        let name = text(&who["name"]);
        let (discs, singles, songs) = std::thread::scope(|s| {
            let discs = s.spawn(|| albums("album", 0));
            let singles = s.spawn(|| albums("single", 0));
            // Spotify ya no da las más escuchadas de un artista: se buscan por su nombre.
            let songs = s.spawn(|| get(format!("/search?type=track&limit=10&q={}", encode(&format!("artist:\"{name}\"")))));
            let take = |r: std::thread::Result<Result<Value>>| r.ok().and_then(Result::ok).unwrap_or(Value::Null);
            (take(discs.join()), take(singles.join()), take(songs.join()))
        });
        let count = |v: &Value| v["total"].as_u64().unwrap_or(0) as usize;
        let date = |v: &Value| text(&v["release_date"]);
        // Vienen del más nuevo al más viejo: el primero que sacó está en la última página.
        let oldest = match count(&discs) {
            n if n > 10 => albums("album", n - 1).unwrap_or(Value::Null),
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
        };
        let mine = |t: &&Value| t["artists"].as_array().into_iter().flatten().any(|a| a["uri"] == uri);
        let tracks = items(&songs["tracks"]).iter().filter(mine).filter_map(|t| track(t, None)).collect();
        (about, tracks)
    }

    /// Canciones de toda la lista, salteadas si es muy larga, para poder mezclarla.
    pub fn sample(&self, source: &Source) -> Result<Vec<Track>> {
        let first = self.page(source, 0)?;
        let mut tracks = first.tracks;
        let mut offsets: Vec<usize> = match first.next {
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
        let Some(device) = device(&v["device"]) else { return Ok(None) };
        Ok(Some(Playback {
            device,
            track: track(&v["item"], None),
            playing: v["is_playing"] == true,
            ms: v["progress_ms"].as_u64().unwrap_or(0),
            shuffle: v["shuffle_state"] == true,
            repeat: text(&v["repeat_state"]),
        }))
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
        let path = format!("/me/player/play?device_id={}", encode(device));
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
        _ => Err(Error::Other(tr("Eso no es una lista.").into())),
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], Vec::as_slice)
}

fn next(v: &Value, offset: usize) -> Option<usize> {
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

fn track(v: &Value, album: Option<&Value>) -> Option<Track> {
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

pub fn first_artist(v: &Value) -> Option<(String, String)> {
    Some((v["uri"].as_str()?.to_owned(), v["name"].as_str()?.to_owned()))
}

fn tile(v: &Value) -> Option<Tile> {
    let uri = v["uri"].as_str()?.to_owned();
    let note = match split(&uri).map(|(kind, _)| kind) {
        Some("album") => names(&v["artists"]),
        Some("artist") => tr("Artista").into(),
        _ => match text(&v["owner"]["display_name"]) {
            owner if owner.is_empty() => tr("Lista").into(),
            owner => tf!("Lista de {}", owner),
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
            .filter_map(|(i, v)| Some(Track { pos: offset + i, ..track(pick(v), album)? }))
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
