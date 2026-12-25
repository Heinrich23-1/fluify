//! Fluify en el panel multimedia del escritorio (MPRIS): qué suena, la portada, los botones y las
//! teclas multimedia. También el ícono junto al reloj. Todo va por D-Bus; si no hay, no pasa nada.

use crate::app::{Act, post};
use crate::idioma::tr;
use crate::player::Now;
use crate::sys::Key;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::connection;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, Value};

const PLACE: &str = "/org/mpris/MediaPlayer2";
const TRACK: &str = "/org/fluify/cancion";
/// Lo que se espera a que la portada esté bajada.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Default, PartialEq)]
struct Song {
    name: String,
    artists: String,
    album: String,
    cover: String,
    ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Shot {
    song: Option<Song>,
    playing: bool,
    volume: u8,
    /// Por dónde va.
    at: u64,
}

impl Shot {
    fn of(now: &Now) -> Self {
        let song = now.item.as_ref().filter(|i| !i.name.is_empty()).map(|i| Song {
            name: i.name.clone(),
            artists: i.artists.clone(),
            album: i.album.clone(),
            cover: i.cover.clone(),
            ms: i.ms,
        });
        Self { song, playing: now.playing, volume: now.volume, at: now.position_ms() }
    }

    /// Dónde va a estar después de ese rato.
    fn after(&self, ago: Duration) -> u64 {
        self.at + if self.playing { ago.as_millis() as u64 } else { 0 }
    }

    /// Saltó a otro punto de la canción: el escritorio no lo puede calcular solo.
    fn jumped(&self, old: &Self, ago: Duration) -> bool {
        self.at.abs_diff(old.after(ago)) > 1500
    }

    fn differs(&self, old: &Self, ago: Duration) -> bool {
        self.song != old.song || self.playing != old.playing || self.volume != old.volume || self.jumped(old, ago)
    }
}

pub struct Panel {
    to: Sender<Shot>,
    last: RefCell<(Shot, Instant)>,
}

impl Panel {
    pub fn new() -> Self {
        let (to, from) = channel();
        // Hilo propio: esperar al escritorio no puede frenar la ventana.
        std::thread::spawn(move || {
            let end = run(&from);
            if cfg!(feature = "simulado") {
                eprintln!("panel del escritorio: {end:?}");
            }
        });
        Self { to, last: RefCell::new((Shot::default(), Instant::now())) }
    }

    pub fn show(&self, now: &Now) {
        let shot = Shot::of(now);
        let mut last = self.last.borrow_mut();
        if shot.differs(&last.0, last.1.elapsed()) {
            *last = (shot.clone(), Instant::now());
            let _ = self.to.send(shot);
        }
    }
}

/// Una tecla o un botón, venga de donde venga.
pub fn press(key: Key) {
    post(move |app| match key {
        Key::Toggle => app.toggle(),
        Key::Next => app.skip(true),
        Key::Previous => app.skip(false),
    });
}

/// Lo último que se mostró, y desde cuándo.
type Shown = Arc<Mutex<(Shot, Instant, Option<String>)>>;

struct Root;

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        crate::window::show();
    }
    fn quit(&self) {
        post(|app| app.quit = true);
    }
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Fluify"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "fluify"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct Player(Shown);

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        press(Key::Next);
    }
    fn previous(&self) {
        press(Key::Previous);
    }
    fn play_pause(&self) {
        press(Key::Toggle);
    }
    fn play(&self) {
        post(|app| if !app.now.playing { app.toggle() });
    }
    fn pause(&self) {
        post(|app| if app.now.playing { app.toggle() });
    }
    fn stop(&self) {
        self.pause();
    }
    /// Se mueve esos millonésimos de segundo desde donde está.
    fn seek(&self, by: i64) {
        post(move |app| {
            let to = (app.now.position_ms() as i64 + by / 1000).max(0) as u64;
            let long = app.now.item.as_ref().map_or(0, |i| i.ms);
            app.act(if long > 0 && to >= long { Act::Next } else { Act::SeekTo(to) });
        });
    }
    fn set_position(&self, _track: ObjectPath<'_>, to: i64) {
        post(move |app| app.act(Act::SeekTo((to / 1000).max(0) as u64)));
    }
    fn open_uri(&self, _uri: &str) {}

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        let shown = self.0.lock().unwrap();
        match (&shown.0.song, shown.0.playing) {
            (None, _) => "Stopped",
            (_, true) => "Playing",
            _ => "Paused",
        }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Value<'_>> {
        let shown = self.0.lock().unwrap();
        let mut all = HashMap::new();
        let Some(song) = &shown.0.song else { return all };
        let mut put = |name: &str, value: Value<'static>| _ = all.insert(name.to_owned(), value);
        put("mpris:trackid", ObjectPath::from_static_str_unchecked(TRACK).into());
        put("mpris:length", (song.ms as i64 * 1000).into());
        put("xesam:title", song.name.clone().into());
        put("xesam:album", song.album.clone().into());
        put("xesam:artist", vec![song.artists.clone()].into());
        if let Some(art) = &shown.2 {
            put("mpris:artUrl", art.clone().into());
        }
        all
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        f64::from(self.0.lock().unwrap().0.volume) / 100.
    }
    #[zbus(property)]
    fn set_volume(&self, to: f64) {
        post(move |app| app.volume(to.clamp(0., 1.) as f32, true));
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        let shown = self.0.lock().unwrap();
        let long = shown.0.song.as_ref().map_or(0, |s| s.ms);
        shown.0.after(shown.1.elapsed()).min(long) as i64 * 1000
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.0.lock().unwrap().0.song.is_some()
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.0.lock().unwrap().0.song.is_some()
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.0.lock().unwrap().0.song.is_some()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

fn run(from: &Receiver<Shot>) -> zbus::Result<()> {
    let shown: Shown = Arc::new(Mutex::new((Shot::default(), Instant::now(), None)));
    let bus = connection::Builder::session()?
        .serve_at(PLACE, Root)?
        .serve_at(PLACE, Player(shown.clone()))?
        .name("org.mpris.MediaPlayer2.fluify")?
        .build()?;
    let player = bus.object_server().interface::<_, Player>(PLACE)?;
    let changed = || -> zbus::Result<()> {
        let it = player.get();
        let to = player.signal_emitter();
        zbus::block_on(async {
            it.metadata_changed(to).await?;
            it.playback_status_changed(to).await?;
            it.volume_changed(to).await?;
            it.can_play_changed(to).await?;
            it.can_pause_changed(to).await?;
            it.can_seek_changed(to).await
        })
    };
    // La portada que falta, y desde cuándo se la espera.
    let mut missing: Option<(String, Instant)> = None;
    loop {
        let shot = if missing.is_some() {
            match from.recv_timeout(Duration::from_millis(400)) {
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                shot => shot.ok(),
            }
        } else {
            match from.recv() {
                Ok(shot) => Some(shot),
                Err(_) => return Ok(()),
            }
        };
        // Si llegaron varios juntos, alcanza con el último.
        if let Some(shot) = shot.map(|shot| from.try_iter().last().unwrap_or(shot)) {
            let (at, jumped) = {
                let mut old = shown.lock().unwrap();
                let same = old.0.song == shot.song;
                let jumped = same && shot.jumped(&old.0, old.1.elapsed());
                if !same {
                    let cover = shot.song.as_ref().map_or("", |s| s.cover.as_str());
                    old.2 = None;
                    missing = (!cover.is_empty()).then(|| (cover.to_owned(), Instant::now()));
                }
                (old.0, old.1) = (shot.clone(), Instant::now());
                (shot.at, jumped)
            };
            changed()?;
            if jumped {
                zbus::block_on(Player::seeked(player.signal_emitter(), at as i64 * 1000))?;
            }
        }
        if let Some((cover, since)) = &missing
            && let Some(art) = picture(cover, since.elapsed() > PATIENCE)
        {
            shown.lock().unwrap().2 = Some(art);
            missing = None;
            changed()?;
        }
    }
}

/// El enlace a la portada ya bajada. `None` si conviene seguir esperándola.
fn picture(cover: &str, tired: bool) -> Option<String> {
    let file = crate::covers::folder().join(crate::covers::name(cover));
    if file.is_file() {
        return Some(link(&file));
    }
    // Con la ventana escondida nadie la baja: que la busque el escritorio.
    tired.then(|| cover.to_owned())
}

fn link(file: &Path) -> String {
    let mut out = String::from("file://");
    for b in file.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ---------- Junto al reloj ----------

pub struct Tray {
    seen: bool,
    playing: bool,
    some: bool,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "fluify".into()
    }
    fn title(&self) -> String {
        "Fluify".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        static ICON: std::sync::OnceLock<Vec<ksni::Icon>> = std::sync::OnceLock::new();
        ICON.get_or_init(|| {
            let Ok(image) = image::load_from_memory(include_bytes!("../../empaque/fluify.png")) else { return Vec::new() };
            let small = image.resize(48, 48, image::imageops::FilterType::Triangle).into_rgba8();
            // Primero la transparencia, como lo pide el escritorio.
            let data = small.pixels().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
            vec![ksni::Icon { width: small.width() as i32, height: small.height() as i32, data }]
        })
        .clone()
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        crate::window::tray(self.seen);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let item = |label: &str, enabled: bool, act: fn(&mut Self)| StandardItem { label: label.into(), enabled, activate: Box::new(act), ..Default::default() }.into();
        vec![
            item(if self.seen { tr("Ocultar") } else { tr("Abrir Fluify") }, true, |t| crate::window::tray(t.seen)),
            item(if self.playing { tr("Pausar") } else { tr("Reproducir") }, self.some, |_| press(Key::Toggle)),
            item(tr("Siguiente"), self.some, |_| press(Key::Next)),
            ksni::MenuItem::Separator,
            item(tr("Salir"), true, |_| post(|app| app.quit = true)),
        ]
    }
}

/// El ícono, mientras Fluify arranque con el sistema o esté escondido.
#[derive(Default)]
pub struct Icon {
    on: Option<ksni::blocking::Handle<Tray>>,
    last: (bool, bool, bool),
    failed: bool,
}

impl Icon {
    pub fn follow(&mut self, wanted: bool, seen: bool, now: &Now) {
        use ksni::blocking::TrayMethods;
        let state = (seen, now.playing, now.item.is_some());
        if !wanted {
            if let Some(old) = self.on.take() {
                old.shutdown();
            }
        } else if let Some(icon) = &self.on {
            if state != self.last {
                icon.update(|t| (t.seen, t.playing, t.some) = state);
            }
        } else if !self.failed {
            // Hay escritorios sin lugar para íconos: se intenta una sola vez.
            let tray = Tray { seen, playing: now.playing, some: now.item.is_some() };
            self.on = tray.assume_sni_available(true).spawn().ok();
            self.failed = self.on.is_none();
        }
        self.last = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avisa_solo_lo_que_cambia() {
        let song = Song { name: "Marea".into(), ms: 200_000, ..Song::default() };
        let old = Shot { song: Some(song), playing: true, volume: 50, at: 10_000 };
        let after = |at: u64| Shot { at, ..old.clone() };
        let second = Duration::from_secs(1);
        assert!(!after(11_100).differs(&old, second));
        assert!(after(60_000).differs(&old, second) && after(60_000).jumped(&old, second));
        assert!(Shot { playing: false, ..after(11_000) }.differs(&old, second));
        assert_eq!(link(Path::new("/a b/ñ.jpg")), "file:///a%20b/%C3%B1.jpg");
    }
}
