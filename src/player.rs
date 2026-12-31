//! Soloist, el reproductor oficial sin ventana de Spotify. Fluify lo instala desde el
//! zip que baja el usuario, lo mantiene abierto y le habla por un WebSocket local.

use crate::idioma::tr;
use crate::tf;
use crate::store::data_dir;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::{Message, WebSocket};

pub const DEVICE: &str = "Fluify";
pub const DOWNLOAD_PAGE: &str =
    "https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates";
const ARCHIVE: &str = if cfg!(windows) { "soloist_release_windows_x86_64" } else { "soloist_release_x86_64" };
const PROGRAM: &str = if cfg!(windows) { "soloist.exe" } else { "soloist" };
const EXPIRED: i32 = 10;
/// Segundos de crossfade con los que arranca. Cero: sin crossfade.
static FADE: AtomicU8 = AtomicU8::new(0);
/// Los que tiene la cuenta, que son los que valen. Más de cien: no se sabe.
static ACCOUNT_FADE: AtomicU8 = AtomicU8::new(u8::MAX);
/// Cada cuánto se alternan leer y escribir en el WebSocket.
const TURN: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Phase {
    /// Falta el programa o su clave.
    #[default]
    Missing,
    Starting,
    /// Esperando que se elija Fluify desde la app de Spotify.
    Pairing,
    Ready,
    Expired,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    pub uri: String,
    pub name: String,
    pub artists: String,
    pub album: String,
    pub album_uri: String,
    pub artist: Option<(String, String)>,
    /// Uri y nombre de cada artista. Vacío si de alguno no se sabe.
    pub crew: Vec<(String, String)>,
    pub cover: String,
    pub ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    Context,
    Track,
}

#[derive(Debug, Clone, Default)]
pub struct Now {
    pub phase: Phase,
    pub pid: u32,
    pub item: Option<Item>,
    pub playing: bool,
    pub buffering: bool,
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub queue: Vec<Item>,
    /// De la fila, las que recomienda Spotify cuando se termina la lista.
    pub auto: HashSet<String>,
    /// De la fila, las que se sumaron a mano.
    pub added: HashSet<String>,
    /// La cuenta suena en esta PC. En falso, lo que cuenta Soloist es de otro dispositivo.
    pub active: Option<bool>,
    /// La playlist o el álbum de donde sale lo que suena.
    pub context: Option<String>,
    anchor: Option<(f64, Instant, f64)>,
}

impl Now {
    pub fn position_ms(&self) -> u64 {
        let Some((start, at, speed)) = self.anchor else {
            return 0;
        };
        let now = start + at.elapsed().as_secs_f64() * 1000.0 * speed;
        let end = self.item.as_ref().map_or(0, |i| i.ms);
        (now.max(0.0) as u64).min(if end == 0 { u64::MAX } else { end })
    }

    /// Mueve la posición sin esperar la confirmación, para que la barra responda.
    pub fn jump(&mut self, ms: u64) {
        let speed = self.anchor.map_or(0.0, |(_, _, s)| s);
        self.anchor = Some((ms as f64, Instant::now(), speed));
    }

    /// Posición y estado de algo que suena en otro dispositivo.
    pub fn place(&mut self, ms: u64, playing: bool) {
        (self.playing, self.buffering) = (playing, false);
        self.anchor = Some((ms as f64, Instant::now(), f64::from(u8::from(playing))));
    }

    fn set_position(&mut self, v: &Value) {
        let Some(ms) = v["position_ms"].as_f64() else {
            return;
        };
        let speed = v["speed"].as_f64().unwrap_or(0.0);
        let sent = v["timestamp_ms"].as_f64().unwrap_or(0.0);
        let clock = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64() * 1000.0);
        // Es el mismo equipo, así que la diferencia de relojes es lo que tardó el aviso.
        // Fuera de lo razonable se ignora: el usuario pudo cambiar la hora.
        let late = clock - sent;
        let late = if sent > 0.0 && (0.0..86_400_000.0).contains(&late) {
            late
        } else {
            0.0
        };
        self.anchor = Some((ms + late * speed, Instant::now(), speed));
    }

    fn set_status(&mut self, v: &Value) {
        if let Some(status) = v.as_str() {
            self.playing = matches!(status, "playing" | "buffering");
            self.buffering = status == "buffering";
        }
    }

    fn set_options(&mut self, v: &Value) {
        if let Some(on) = v["shuffle"].as_bool() {
            self.shuffle = on;
        }
        match v["repeat"].as_str() {
            Some("off") => self.repeat = Repeat::Off,
            Some("context") => self.repeat = Repeat::Context,
            Some("track") => self.repeat = Repeat::Track,
            _ => {}
        }
    }

    fn set_volume(&mut self, v: &Value) {
        if let Some(n) = v.as_f64() {
            self.volume = n.clamp(0.0, 100.0) as u8;
        }
    }

    fn set_item(&mut self, v: &Value) {
        let mut new = entity(v);
        // Algunos avisos traen la canción sin carátula ni artista: se conserva lo sabido.
        if let (Some(new), Some(old)) = (&mut new, &self.item)
            && new.uri == old.uri
        {
            for (to, from) in [
                (&mut new.name, &old.name),
                (&mut new.artists, &old.artists),
                (&mut new.album, &old.album),
                (&mut new.album_uri, &old.album_uri),
                (&mut new.cover, &old.cover),
            ] {
                if to.is_empty() {
                    to.clone_from(from);
                }
            }
            if new.artist.is_none() {
                new.artist.clone_from(&old.artist);
            }
            if new.crew.is_empty() {
                new.crew.clone_from(&old.crew);
            }
            if new.ms == 0 {
                new.ms = old.ms;
            }
        }
        // Lo que sigue en la fila ya se conoce entero, aunque el aviso traiga solo la uri.
        if let Some(new) = &mut new
            && new.artists.is_empty()
            && let Some(known) = self.queue.iter().find(|q| q.uri == new.uri && !q.artists.is_empty())
        {
            new.clone_from(known);
        }
        self.item = new;
    }

    /// Aplica un aviso de Soloist. Devuelve el mensaje si era un error.
    fn apply(&mut self, v: &Value) -> Option<String> {
        self.active = v["is_active"].as_bool().or(self.active);
        if let Some(uri) = v["context"]["uri"].as_str().filter(|u| !u.is_empty()) {
            self.context = Some(uri.to_owned());
        }
        match v["type"].as_str()? {
            "auth_state" => {
                self.phase = if v["logged_in"] == true {
                    Phase::Ready
                } else {
                    Phase::Pairing
                };
            }
            "playback_state" => {
                self.set_item(&v["item"]);
                self.set_status(&v["status"]);
                self.set_position(&v["position"]);
                self.set_volume(&v["volume"]);
                self.set_options(&v["options"]);
            }
            "position_sync" => self.set_position(&v["position"]),
            "track_changed" => self.set_item(&v["item"]),
            "playback_changed" => self.set_status(&v["status"]),
            "volume_changed" => self.set_volume(&v["volume"]),
            "options_changed" => self.set_options(&v["options"]),
            "queue_changed" => {
                let of = |source: &str| {
                    let all = v["upcoming"].as_array().into_iter().flatten().filter(|q| q["source"] == source);
                    all.filter_map(|q| q["item"]["uri"].as_str().map(str::to_owned)).collect()
                };
                (self.auto, self.added) = (of("autoplay"), of("queue"));
                self.queue = v["upcoming"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|q| entity(&q["item"]))
                    .collect();
            }
            "error" => return Some(v["message"].as_str().unwrap_or_default().to_owned()),
            _ => {}
        }
        None
    }
}

fn entity(v: &Value) -> Option<Item> {
    let uri = v["uri"].as_str().filter(|u| !u.is_empty())?;
    let d = &v["decorations"];
    let name = |v: &Value| v["decorations"]["identity"]["name"].as_str().map(str::to_owned);
    let parent = &d["parent"]["entity"];
    let artists: Vec<String> = d["creators"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| name(&c["entity"]))
        .collect();
    let crew = d["creators"].as_array().into_iter().flatten();
    let crew = crew.map(|c| c["entity"]["uri"].as_str().map(str::to_owned).zip(name(&c["entity"])));
    Some(Item {
        uri: uri.to_owned(),
        crew: crew.collect::<Option<_>>().unwrap_or_default(),
        name: name(v).unwrap_or_default(),
        artists: artists.join(", "),
        album: name(parent).unwrap_or_default(),
        album_uri: parent["uri"].as_str().unwrap_or_default().to_owned(),
        artist: d["creators"][0]["entity"]["uri"].as_str().map(str::to_owned).zip(name(&d["creators"][0]["entity"])),
        cover: picture(d)
            .or_else(|| picture(&parent["decorations"]))
            .unwrap_or_default(),
        ms: d["playback"]["duration_ms"].as_f64().unwrap_or(0.0) as u64,
    })
}

fn picture(decorations: &Value) -> Option<String> {
    let all = decorations["visual_identity"]["cover"].as_array()?;
    let url = ["large", "xlarge", "default", "small"]
        .iter()
        .find_map(|size| all.iter().find(|c| c["size"].as_str() == Some(size)))
        .or(all.first())?["url"]
        .as_str()?;
    Some(match url.strip_prefix("spotify:image:") {
        Some(id) => format!("https://i.scdn.co/image/{id}"),
        None => url.to_owned(),
    })
}

enum Order {
    Say(Value),
    /// Arranca, o vuelve a arrancar, con esta clave.
    Start { key: String, volume: Option<u8> },
}

pub struct Player {
    orders: Sender<Order>,
}

impl Player {
    pub fn new(notify: impl Fn(Now) + Send + 'static, complain: impl Fn(String) + Send + 'static) -> Self {
        let (orders, inbox) = channel();
        std::thread::spawn(move || supervise(&inbox, &notify, &complain));
        Self { orders }
    }

    /// `fade`: segundos de crossfade. El reproductor los lee solo al arrancar.
    pub fn start(&self, key: String, volume: Option<u8>, fade: Option<u8>) {
        FADE.store(fade.unwrap_or(0), Ordering::Relaxed);
        let _ = self.orders.send(Order::Start { key, volume });
    }

    pub fn say(&self, command: &str) {
        self.send(json!({ "type": "command", "command": command }));
    }

    pub fn set(&self, command: &str, field: &str, value: impl Into<Value>) {
        self.send(json!({ "type": "command", "command": command, field: value.into() }));
    }

    pub fn repeat(&self, mode: Repeat) {
        // Primero se apaga uno y después se fija el otro, como indica Spotify.
        let (first, second, on) = match mode {
            Repeat::Off => ("set_repeat_track", "set_repeat_context", false),
            Repeat::Context => ("set_repeat_track", "set_repeat_context", true),
            Repeat::Track => ("set_repeat_context", "set_repeat_track", true),
        };
        self.set(first, "enabled", false);
        self.set(second, "enabled", on);
    }

    fn send(&self, v: Value) {
        let _ = self.orders.send(Order::Say(v));
    }
}

/// Los segundos con los que arrancó.
pub fn started_fade() -> u8 {
    FADE.load(Ordering::Relaxed)
}

pub fn set_account_fade(seconds: u8) {
    ACCOUNT_FADE.store(seconds, Ordering::Relaxed);
}

/// Los segundos de la cuenta, si ya se saben.
pub fn account_fade() -> Option<u8> {
    Some(ACCOUNT_FADE.load(Ordering::Relaxed)).filter(|s| *s < 100)
}

/// Lo que el reproductor le puede estar restando a cada canción, en milisegundos.
pub fn fade_ms() -> u32 {
    u32::from(account_fade().unwrap_or_else(started_fade)) * 1000
}

fn folder() -> PathBuf {
    data_dir().join("soloist")
}

fn program() -> PathBuf {
    #[cfg(feature = "simulado")]
    if let Some(path) = std::env::var_os("FLUIFY_SOLOIST") {
        return path.into();
    }
    folder().join("programa").join(PROGRAM)
}

pub fn installed() -> bool {
    program().is_file()
}

/// Spotify hace que cada versión de Soloist deje de andar a los 90 días de armada.
const LIFE: i64 = 90 * 86_400;

/// Cuándo vence el Soloist instalado, en segundos desde 1970.
pub fn expires() -> Option<i64> {
    let mut ask = Command::new(program());
    ask.arg("--version").stdin(Stdio::null()).stderr(Stdio::null());
    crate::sys::hide_console(&mut ask);
    let said = ask.output().ok()?;
    let built = built(&String::from_utf8_lossy(&said.stdout), crate::hora::now()).or_else(|| {
        // Si no se entiende lo que dice, cuenta desde que se instaló.
        let since = fs::metadata(program()).and_then(|m| m.modified()).ok()?;
        Some(since.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
    })?;
    Some(built + LIFE)
}

/// La fecha en que se armó, de "soloist 2.1.1.6 build 1797984082 (20261223) (gf827bc67b2)".
fn built(said: &str, now: i64) -> Option<i64> {
    let day = |n: &str| crate::hora::parse(&format!("{}-{}-{}T00:00:00", &n[..4], &n[4..6], &n[6..]));
    let numbers = said.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.bytes().all(|b| b.is_ascii_digit()));
    let read = |n: &str| match n.len() {
        10 => n.parse().ok(),
        8 => Some(day(n)),
        _ => None,
    };
    // Tiene que ser una fecha posible: ni de antes de Soloist ni del futuro.
    numbers.filter_map(read).find(|at| (1_735_689_600..now + 2 * 86_400).contains(at))
}

enum End {
    /// Llegó otra orden de arranque.
    Restart(String, Option<u8>),
    Expired,
    Died(String),
    /// La app se está cerrando.
    Quit,
}

fn supervise(inbox: &Receiver<Order>, notify: &impl Fn(Now), complain: &impl Fn(String)) {
    let mut failures = 0u32;
    let mut pending: Option<(String, Option<u8>)> = None;
    loop {
        let (key, volume) = match pending.take() {
            Some(start) => start,
            None => match inbox.recv() {
                Ok(Order::Start { key, volume }) => {
                    failures = 0;
                    (key, volume)
                }
                Ok(Order::Say(_)) => continue,
                Err(_) => return,
            },
        };
        let mut now = Now {
            phase: Phase::Starting,
            volume: volume.unwrap_or(60),
            ..Now::default()
        };
        notify(now.clone());
        let began = Instant::now();
        let end = session(&key, volume, inbox, &mut now, notify, complain);
        let last_volume = Some(now.volume);
        now = Now {
            volume: now.volume,
            ..Now::default()
        };
        match end {
            End::Quit => return,
            End::Restart(key, volume) => {
                failures = 0;
                pending = Some((key, volume));
            }
            End::Expired => {
                now.phase = Phase::Expired;
                notify(now);
            }
            End::Died(why) => {
                failures = if began.elapsed() > Duration::from_secs(60) {
                    1
                } else {
                    failures + 1
                };
                if failures < 3 {
                    std::thread::sleep(Duration::from_secs(u64::from(failures)));
                    pending = Some((key, last_volume));
                } else {
                    now.phase = Phase::Failed(why);
                    notify(now);
                }
            }
        }
    }
}

struct Running {
    child: Child,
    _leash: Option<crate::sys::Leash>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Dónde guarda Soloist lo suyo.
pub fn data() -> PathBuf {
    folder().join("datos")
}

fn log_file() -> PathBuf {
    folder().join("registro.txt")
}

/// La última línea con contenido, sin la clave por si Soloist la hubiera repetido.
fn last_words(key: &str) -> String {
    let log = fs::read(log_file()).unwrap_or_default();
    let log = String::from_utf8_lossy(&log);
    let line = log.lines().rev().map(str::trim).find(|l| !l.is_empty());
    let line = line.unwrap_or(tr("Soloist se cerró sin decir por qué."));
    let line = if key.is_empty() { line.to_owned() } else { line.replace(key, "…") };
    line.chars().take(220).collect()
}

fn launch(key: &str, volume: Option<u8>) -> io::Result<Running> {
    let data = data();
    fs::create_dir_all(&data)?;
    crate::fundido::tell(&data, Some(FADE.load(Ordering::Relaxed)).filter(|s| *s > 0));
    // De una ejecución anterior: harían conectar con un puerto que ya no existe.
    let _ = fs::remove_file(data.join("ws.addr"));
    let _ = fs::remove_file(data.join("ws.port"));
    let log = File::create(log_file())?;
    let mut command = Command::new(program());
    command
        .args(["--device-name", DEVICE, "--ws", "127.0.0.1:0", "--api-key", key])
        .arg("--data-dir")
        .arg(&data)
        .arg("--cache-dir")
        .arg(folder().join("cache"))
        .args(["--cache-size", "512"])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    if let Some(v) = volume {
        command.args(["--initial-volume", &v.to_string()]);
    }
    crate::sys::hide_console(&mut command);
    let child = command.spawn()?;
    let leash = crate::sys::Leash::new(&child);
    Ok(Running {
        child,
        _leash: leash,
    })
}

fn address() -> Option<SocketAddr> {
    let data = folder().join("datos");
    let read = |name: &str| fs::read_to_string(data.join(name)).ok();
    let port: u16 = read("ws.port")?.trim().parse().ok()?;
    let host = read("ws.addr").unwrap_or_default();
    let host: IpAddr = host.trim().parse().unwrap_or(IpAddr::from([127, 0, 0, 1]));
    // Aunque el archivo dijera otra cosa, las órdenes no salen de este equipo.
    host.is_loopback().then_some(SocketAddr::new(host, port))
}

fn connect() -> Option<WebSocket<TcpStream>> {
    let address = address()?;
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let (socket, _) = tungstenite::client(format!("ws://{address}/"), stream).ok()?;
    socket.get_ref().set_read_timeout(Some(TURN)).ok()?;
    let _ = socket.get_ref().set_nodelay(true);
    Some(socket)
}

fn session(
    key: &str,
    volume: Option<u8>,
    inbox: &Receiver<Order>,
    now: &mut Now,
    notify: &impl Fn(Now),
    complain: &impl Fn(String),
) -> End {
    let mut running = match launch(key, volume) {
        Ok(running) => running,
        Err(e) => return End::Died(tf!("No pude abrir Soloist: {}", e)),
    };
    now.pid = running.child.id();
    let started = Instant::now();
    let mut socket: Option<WebSocket<TcpStream>> = None;
    loop {
        if let Ok(Some(status)) = running.child.try_wait() {
            return if status.code() == Some(EXPIRED) {
                End::Expired
            } else {
                End::Died(last_words(key))
            };
        }
        let Some(ws) = &mut socket else {
            socket = connect();
            if socket.is_none() {
                if started.elapsed() > Duration::from_secs(30) {
                    return End::Died(tr("Soloist no respondió al arrancar.").into());
                }
                match inbox.recv_timeout(Duration::from_millis(200)) {
                    Ok(Order::Start { key, volume }) => return End::Restart(key, volume),
                    Err(RecvTimeoutError::Disconnected) => return End::Quit,
                    _ => {}
                }
            }
            continue;
        };
        loop {
            match inbox.try_recv() {
                Ok(Order::Say(v)) => {
                    if ws.send(Message::text(v.to_string())).is_err() {
                        return End::Died(tr("Se cortó la conexión con Soloist.").into());
                    }
                }
                Ok(Order::Start { key, volume }) => return End::Restart(key, volume),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return End::Quit,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        match ws.read() {
            Ok(Message::Text(message)) => {
                let Ok(v) = serde_json::from_str::<Value>(&message) else {
                    continue;
                };
                match now.apply(&v) {
                    Some(error) => complain(error),
                    None => notify(now.clone()),
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(_) => {
                // Si se está cerrando solo, en un momento se sabrá su código de salida.
                std::thread::sleep(Duration::from_millis(500));
                if let Ok(Some(status)) = running.child.try_wait()
                    && status.code() == Some(EXPIRED)
                {
                    return End::Expired;
                }
                return End::Died(tr("Se cortó la conexión con Soloist.").into());
            }
        }
    }
}

/// Un Soloist en Descargas más nuevo que el instalado.
pub fn find_newer() -> Option<PathBuf> {
    let since = changed(&program());
    find_download().filter(|p| changed(p) > since)
}

/// El Soloist más nuevo en Descargas o en el escritorio: el zip, o la carpeta si ya se descomprimió.
pub fn find_download() -> Option<PathBuf> {
    crate::sys::usual_folders().iter().filter_map(|f| newest(f)).max_by_key(|p| changed(p))
}

/// Busca Soloist en la carpeta que eligió quien usa la app, suelto o todavía en su zip.
pub fn find_in(folder: &Path) -> Option<PathBuf> {
    holder(folder, 3).or_else(|| newest(folder))
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// El navegador o quien lo guarda pueden cambiarle el nombre: alcanza con que diga Soloist y lo contenga.
fn newest(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let path = e.path();
            name.contains("soloist") && if path.is_dir() { holder(&path, 2).is_some() } else { name == PROGRAM || wrapped(&name) && packed(&path) }
        })
        .map(|e| if e.path().is_dir() || wrapped(&e.file_name().to_string_lossy().to_ascii_lowercase()) { e.path() } else { folder.to_owned() })
        .max_by_key(|p| changed(p))
}

/// Spotify lo reparte en un zip para Windows, y en un .tar.gz para Linux.
fn wrapped(name: &str) -> bool {
    if cfg!(windows) {
        name.ends_with(".zip")
    } else {
        // Los de otros procesadores y el de Mac traen lo mismo adentro: se distinguen por el nombre.
        (name.ends_with(".tar.gz") || name.ends_with(".tgz")) && !name.contains("_arm") && !name.contains("_osx")
    }
}

/// Trae Soloist para este sistema. Uno dañado también vale: al instalarlo se avisa.
fn packed(path: &Path) -> bool {
    let ours = |n: &str| n.rsplit(['/', '\\']).next().is_some_and(|n| n.eq_ignore_ascii_case(PROGRAM));
    inside(path, ours).unwrap_or_else(|| path.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with(ARCHIVE)))
}

/// Si alguno de los archivos que trae cumple. `None` si no se puede leer.
#[cfg(windows)]
fn inside(path: &Path, ours: impl Fn(&str) -> bool) -> Option<bool> {
    let zip = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    Some(zip.file_names().any(|n| n.is_ok_and(|n| ours(&n))))
}

#[cfg(windows)]
fn extract(archive: &Path, to: &Path) -> io::Result<()> {
    // `extract` rechaza las rutas que intentan salir de la carpeta.
    Ok(zip::ZipArchive::new(File::open(archive)?)?.extract(to)?)
}

#[cfg(not(windows))]
fn inside(path: &Path, ours: impl Fn(&str) -> bool) -> Option<bool> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(path).ok()?));
    let mut any = false;
    for e in tar.entries().ok()? {
        let e = e.ok()?;
        any = true;
        if e.header().entry_type().is_file() && ours(&e.path().ok()?.to_string_lossy()) {
            return Some(true);
        }
    }
    any.then_some(false)
}

#[cfg(not(windows))]
fn extract(archive: &Path, to: &Path) -> io::Result<()> {
    // `unpack` saltea las rutas que intentan salir de la carpeta, y conserva el permiso para ejecutar.
    tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?)).unpack(to)
}

pub fn install(archive: &Path) -> Result<(), String> {
    unpack(archive, &folder())
}

/// Descomprime o copia aparte y cambia la carpeta entera al final, sin mezclar versiones.
fn unpack(archive: &Path, folder: &Path) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| tf!("No pude instalar Soloist: {}", e);
    let (fresh, target) = (folder.join("nuevo"), folder.join("programa"));
    if fresh.exists() {
        fs::remove_dir_all(&fresh).map_err(|e| fail(&e))?;
    }
    fs::create_dir_all(&fresh).map_err(|e| fail(&e))?;
    if archive.is_dir() {
        let source = holder(archive, 2).ok_or(if cfg!(windows) { tr("Esa carpeta no contiene soloist.exe.") } else { tr("Esa carpeta no contiene Soloist.") })?;
        let whole = own_folder(&source);
        let named = source.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("soloist"));
        for e in fs::read_dir(&source).map_err(|e| fail(&e))?.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if e.path().is_file() && (whole || name == PROGRAM || name.ends_with(".dll")) {
                fs::copy(e.path(), fresh.join(e.file_name())).map_err(|e| fail(&e))?;
            } else if e.path().is_dir() && whole && named {
                copy_all(&e.path(), &fresh.join(e.file_name())).map_err(|e| fail(&e))?;
            }
        }
    } else {
        extract(archive, &fresh).map_err(|_| tr("El archivo descargado está incompleto o dañado. Descárgalo de nuevo.").to_owned())?;
    }
    let root = holder(&fresh, 2).ok_or(if cfg!(windows) { tr("Ese zip no contiene soloist.exe.") } else { tr("Ese archivo no contiene Soloist.") })?;
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| fail(&e))?;
    }
    fs::rename(&root, &target).map_err(|e| fail(&e))?;
    let _ = fs::remove_dir_all(&fresh);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Al copiarlo de un disco con formato de Windows se pierde el permiso.
        let _ = fs::set_permissions(target.join(PROGRAM), fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let goal = to.join(e.file_name());
        if e.path().is_dir() { copy_all(&e.path(), &goal)? } else { fs::copy(e.path(), goal).map(drop)? }
    }
    Ok(())
}

/// Es una carpeta solo de Soloist. Si está suelto entre otras cosas, no hay que copiar todo lo demás.
fn own_folder(folder: &Path) -> bool {
    let sizes: Vec<u64> = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).collect();
    sizes.len() <= 40 && sizes.iter().sum::<u64>() < 300 * 1024 * 1024
}

/// La carpeta que contiene el programa: el archivo puede traerlo dentro de otra.
fn holder(folder: &Path, depth: u32) -> Option<PathBuf> {
    if folder.join(PROGRAM).is_file() {
        return Some(folder.to_owned());
    }
    if depth == 0 {
        return None;
    }
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .find_map(|e| holder(&e.path(), depth - 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use std::io::Write;

    #[test]
    fn sabe_cuando_se_armo_soloist() {
        let now = 1_798_026_600;
        assert_eq!(built("soloist 2.1.1.6 build 1797984082 (20261223) (gf827bc67b2) (windows/x86_64)", now), Some(1_797_984_082));
        assert_eq!(built("soloist 3.0 (20261201)", now), Some(1_796_083_200));
        assert_eq!(built("soloist 3.0 (g12345678)", now), None);
        assert_eq!(built("build 9999999999", now), None);
    }

    #[test]
    fn sigue_los_avisos_del_reproductor() {
        let mut now = Now::default();
        now.apply(&json!({"type": "auth_state", "logged_in": false}));
        assert_eq!(now.phase, Phase::Pairing);
        now.apply(&json!({"type": "auth_state", "logged_in": true}));
        assert_eq!(now.phase, Phase::Ready);
        now.apply(&json!({
            "type": "playback_state", "status": "playing", "volume": 35,
            "position": {"position_ms": 5000, "timestamp_ms": 0, "speed": 1.0},
            "options": {"shuffle": true, "repeat": "track"},
            "item": {"uri": "spotify:track:1", "decorations": {
                "identity": {"name": "Tema"},
                "creators": [{"entity": {"decorations": {"identity": {"name": "Ana"}}}}],
                "parent": {"entity": {"decorations": {"identity": {"name": "Disco"},
                    "visual_identity": {"cover": [{"url": "spotify:image:ab", "size": "large"}]}}}},
                "playback": {"duration_ms": 200000}}}
        }));
        let item = now.item.clone().unwrap();
        assert_eq!((item.artists.as_str(), item.album.as_str()), ("Ana", "Disco"));
        assert_eq!(item.cover, "https://i.scdn.co/image/ab");
        assert!(now.playing && now.shuffle && now.repeat == Repeat::Track && now.volume == 35);
        assert!((5000..5500).contains(&now.position_ms()));

        // La misma canción con menos datos no borra lo que ya se sabía.
        now.apply(&json!({"type": "track_changed", "item": {"uri": "spotify:track:1"}}));
        assert_eq!(now.item.clone().unwrap(), item);

        // Otro dispositivo se llevó la música: la sigue contando, pero no suena acá.
        assert_eq!(now.active, None);
        now.apply(&json!({"type": "context_changed", "context": {"uri": "spotify:playlist:x"}}));
        assert_eq!(now.context.as_deref(), Some("spotify:playlist:x"));
        now.apply(&json!({"type": "device_changed", "is_active": false, "device_name": "Fluify"}));
        now.apply(&json!({"type": "playback_changed", "status": "playing"}));
        assert_eq!((now.active, now.playing), (Some(false), true));
    }

    /// La terminación de las descargas de Soloist en este sistema, y el nombre de otro.
    #[cfg(windows)]
    const KIND: (&str, &str) = (".zip", "soloist");
    #[cfg(not(windows))]
    const KIND: (&str, &str) = (".tar.gz", "soloist.exe");

    /// Arma una descarga con un solo archivo adentro.
    #[cfg(windows)]
    fn pack(to: &Path, inside: &str, bytes: &[u8]) {
        let mut zip = zip::ZipWriter::new(File::create(to).unwrap());
        zip.start_file(inside, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap();
    }

    #[cfg(not(windows))]
    fn pack(to: &Path, inside: &str, bytes: &[u8]) {
        let zip = flate2::write::GzEncoder::new(File::create(to).unwrap(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(zip);
        let mut head = tar::Header::new_gnu();
        head.set_size(bytes.len() as u64);
        head.set_mode(0o755);
        tar.append_data(&mut head, inside, bytes).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn instala_desde_una_descarga_con_carpeta_intermedia() {
        let base = std::env::temp_dir().join(format!("fluify-zip-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let archive = base.join(format!("{ARCHIVE} (1){}", KIND.0));
        pack(&archive, &format!("soloist/{PROGRAM}"), b"v2");
        assert_eq!(newest(&base), Some(archive.clone()));

        let target = base.join("instalado");
        fs::create_dir_all(target.join("programa")).unwrap();
        fs::write(target.join("programa/viejo.dll"), b"v1").unwrap();
        unpack(&archive, &target).unwrap();
        assert_eq!(fs::read(target.join("programa").join(PROGRAM)).unwrap(), b"v2");
        assert!(!target.join("programa/viejo.dll").exists());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn encuentra_soloist_donde_se_lo_elija() {
        let base = std::env::temp_dir().join(format!("fluify-elegida-{}", std::process::id()));
        fs::create_dir_all(base.join("juegos/otra")).unwrap();
        // Un zip de otro sistema, o que solo se llama parecido, no sirve.
        pack(&base.join(format!("soloist_release_otro{}", KIND.0)), &format!("soloist/{}", KIND.1), b"v4");
        assert_eq!(find_in(&base), None);
        let mine = base.join(format!("mi soloist{}", KIND.0));
        pack(&mine, if cfg!(windows) { "Soloist.exe" } else { "./soloist" }, b"v4");
        assert_eq!(find_in(&base), Some(mine));
        // Suelto entre muchas otras cosas, copia solo lo suyo.
        fs::write(base.join(PROGRAM), b"v5").unwrap();
        for i in 0..50 {
            fs::write(base.join(format!("foto {i}.jpg")), b"no").unwrap();
        }
        assert_eq!(find_in(&base), Some(base.clone()));
        let target = base.join("instalado");
        unpack(&base, &target).unwrap();
        assert_eq!(fs::read_dir(target.join("programa")).unwrap().count(), 1);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn instala_desde_una_carpeta_ya_descomprimida() {
        let base = std::env::temp_dir().join(format!("fluify-carpeta-{}", std::process::id()));
        let source = base.join(ARCHIVE);
        fs::create_dir_all(&source).unwrap();
        assert_eq!(newest(&base), None);
        fs::write(source.join(PROGRAM), b"v3").unwrap();
        fs::create_dir_all(source.join("datos")).unwrap();
        fs::write(source.join("datos/algo.bin"), b"x").unwrap();
        assert_eq!(newest(&base), Some(source.clone()));

        let target = base.join("instalado");
        unpack(&source, &target).unwrap();
        assert_eq!(fs::read(target.join("programa").join(PROGRAM)).unwrap(), b"v3");
        assert!(target.join("programa/datos/algo.bin").exists());
        // La descarga queda como estaba.
        assert!(source.join(PROGRAM).exists());
        fs::remove_dir_all(&base).unwrap();
    }
}
