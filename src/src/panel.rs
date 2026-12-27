//! Fluify en el panel multimedia de Windows: qué suena, la portada y los botones.
//! Si Windows no lo ofrece, no pasa nada: las teclas multimedia siguen andando.

use crate::app::{self, post};
use crate::player::Now;
use crate::sys::Key;
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::*;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref, Result, factory};

/// Cada cuánto se corrige el punto por el que va.
const SYNC: Duration = Duration::from_secs(5);
/// Lo que se espera a que la portada esté bajada.
const PATIENCE: Duration = Duration::from_secs(4);
/// Una misma tecla puede llegar por el panel y por el atajo.
const ECHO: Duration = Duration::from_millis(120);

#[derive(Clone, Debug, Default, PartialEq)]
struct Song {
    uri: String,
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
    /// Por dónde va.
    at: u64,
}

pub struct Panel {
    to: Sender<Shot>,
    last: RefCell<(Shot, Instant)>,
}

/// Una tecla o un botón, venga de donde venga.
pub fn press(key: Key) {
    static LAST: Mutex<Option<(Key, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if last.is_some_and(|(k, at)| k == key && at.elapsed() < ECHO) {
        return;
    }
    *last = Some((key, Instant::now()));
    drop(last);
    post(move |app| match key {
        Key::Toggle => app.toggle(),
        Key::Next => app.skip(true),
        Key::Previous => app.skip(false),
    });
}

impl Shot {
    fn of(now: &Now) -> Self {
        let song = now.item.as_ref().filter(|i| !i.name.is_empty()).map(|i| Song {
            uri: i.uri.clone(),
            name: i.name.clone(),
            artists: i.artists.clone(),
            album: i.album.clone(),
            cover: i.cover.clone(),
            ms: i.ms,
        });
        Self { song, playing: now.playing, at: now.position_ms() }
    }

    /// Hay que contarle a Windows algo que no puede calcular solo.
    fn differs(&self, old: &Self, ago: Duration) -> bool {
        let expected = old.at + if old.playing { ago.as_millis() as u64 } else { 0 };
        self.song != old.song || self.playing != old.playing || self.at.abs_diff(expected) > 1500 || (self.playing && ago >= SYNC)
    }
}

impl Panel {
    pub fn new(window: HWND) -> Self {
        let (to, from) = channel();
        let window = window.0 as isize;
        // Hilo propio: leer la portada o esperar a Windows no puede frenar la ventana.
        std::thread::spawn(move || {
            // SAFETY: COM queda abierto en este hilo hasta que termina.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let end = run(HWND(window as _), &from);
            if cfg!(feature = "simulado") {
                eprintln!("panel de Windows: {end:?}");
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

fn run(window: HWND, from: &Receiver<Shot>) -> Result<()> {
    // SAFETY: es una ventana de este programa.
    let controls: SystemMediaTransportControls = unsafe { factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(window)? };
    controls.SetIsEnabled(false)?;
    controls.SetIsPlayEnabled(true)?;
    controls.SetIsPauseEnabled(true)?;
    controls.SetIsNextEnabled(true)?;
    controls.SetIsPreviousEnabled(true)?;
    controls.ButtonPressed(&TypedEventHandler::new(|_, args: Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
        match args.ok()?.Button()? {
            SystemMediaTransportControlsButton::Play => post(|app| if !app.now.playing { app.toggle() }),
            SystemMediaTransportControlsButton::Pause => post(|app| if app.now.playing { app.toggle() }),
            SystemMediaTransportControlsButton::Next => press(Key::Next),
            SystemMediaTransportControlsButton::Previous => press(Key::Previous),
            _ => {}
        }
        Ok(())
    }))?;
    // Sin esto anda todo menos mover la canción desde el panel.
    let _ = controls.PlaybackPositionChangeRequested(&TypedEventHandler::new(|_, args: Ref<PlaybackPositionChangeRequestedEventArgs>| {
        let to = args.ok()?.RequestedPlaybackPosition()?.Duration.max(0) as u64 / 10_000;
        post(move |app| app.act(app::Act::SeekTo(to)));
        Ok(())
    }));

    let mut shown: Option<Song> = None;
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
            let Some(song) = &shot.song else {
                (shown, missing) = (None, None);
                controls.SetIsEnabled(false)?;
                continue;
            };
            if shown.as_ref() != Some(song) {
                describe(&controls, song, None)?;
                missing = (!song.cover.is_empty()).then(|| (song.cover.clone(), Instant::now()));
                shown = Some(song.clone());
            }
            controls.SetPlaybackStatus(if shot.playing { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })?;
            controls.SetIsEnabled(true)?;
            let _ = timeline(&controls, song.ms, shot.at);
        }
        if let (Some((cover, since)), Some(song)) = (&missing, &shown)
            && let Some(picture) = picture(cover, since.elapsed() > PATIENCE)
        {
            if let Ok(picture) = picture {
                let _ = describe(&controls, song, Some(&picture));
            }
            missing = None;
        }
    }
}

fn describe(controls: &SystemMediaTransportControls, song: &Song, picture: Option<&RandomAccessStreamReference>) -> Result<()> {
    let display = controls.DisplayUpdater()?;
    display.ClearAll()?;
    display.SetType(MediaPlaybackType::Music)?;
    let text = display.MusicProperties()?;
    text.SetTitle(&HSTRING::from(&song.name))?;
    text.SetArtist(&HSTRING::from(&song.artists))?;
    text.SetAlbumTitle(&HSTRING::from(&song.album))?;
    if let Some(picture) = picture {
        display.SetThumbnail(picture)?;
    }
    display.Update()
}

fn timeline(controls: &SystemMediaTransportControls, long: u64, at: u64) -> Result<()> {
    let span = |ms: u64| TimeSpan { Duration: ms as i64 * 10_000 };
    let line = SystemMediaTransportControlsTimelineProperties::new()?;
    line.SetStartTime(span(0))?;
    line.SetMinSeekTime(span(0))?;
    line.SetPosition(span(at.min(long)))?;
    line.SetMaxSeekTime(span(long))?;
    line.SetEndTime(span(long))?;
    controls.UpdateTimelineProperties(&line)
}

/// La portada ya bajada. `None` si conviene seguir esperándola.
fn picture(cover: &str, tired: bool) -> Option<Result<RandomAccessStreamReference>> {
    match std::fs::read(crate::covers::folder().join(crate::covers::name(cover))) {
        Ok(bytes) => Some(stream(&bytes)),
        // Con la ventana escondida nadie la baja: que la busque Windows.
        Err(_) if tired => Some(Uri::CreateUri(&HSTRING::from(cover)).and_then(|uri| RandomAccessStreamReference::CreateFromUri(&uri))),
        Err(_) => None,
    }
}

fn stream(bytes: &[u8]) -> Result<RandomAccessStreamReference> {
    let memory = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&memory)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    memory.Seek(0)?;
    RandomAccessStreamReference::CreateFromStream(&memory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avisa_solo_lo_que_cambia() {
        let song = Song { name: "Marea".into(), ms: 200_000, ..Song::default() };
        let old = Shot { song: Some(song), playing: true, at: 10_000 };
        let after = |at: u64| Shot { at, ..old.clone() };
        let second = Duration::from_secs(1);
        assert!(!after(11_100).differs(&old, second));
        assert!(after(60_000).differs(&old, second));
        assert!(Shot { playing: false, ..after(11_000) }.differs(&old, second));
        assert!(after(16_000).differs(&old, SYNC + second));
        let still = Shot { playing: false, ..old.clone() };
        assert!(!still.clone().differs(&still, SYNC * 3));
    }

    #[test]
    fn sin_portada_espera_y_despues_la_busca_windows() {
        assert!(picture("https://i.scdn.co/image/no-existe", false).is_none());
    }
}
