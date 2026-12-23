//! Tu música: los archivos propios en la app. Suenan aparte de Spotify, con su propia fila:
//! Spotify no permite mezclar sus canciones con las de otro lado.

use crate::api::{Source, Track};
use crate::app::{Act, App, Place, item_of, post};
use crate::fundido;
use crate::idioma::tr;
use crate::musica::{self, is_own};
use crate::player::{Now, Repeat};
use crate::tf;
use crate::tocador::{Deck, News, Order};
use crate::view::*;
use std::time::{Duration, Instant};

const FOLDER: &str = "M3.500 6.500h6l2 2.500h9v10.500h-17z";

/// Lo que está sonando de la música propia.
pub struct Playing {
    list: Vec<Track>,
    at: usize,
    /// Los avisos de una canción anterior traen otro número.
    turn: u64,
    /// Seguidas que no se pudieron abrir.
    broken: usize,
    since: Instant,
}

impl App {
    pub fn act_own(&mut self, act: Act) {
        match act {
            Act::Own => self.show(Place::own()),
            Act::OwnAdd(folder) => self.add_own(folder),
            Act::OwnRemove(tracks) => {
                let uris: Vec<String> = tracks.iter().map(|t| t.uri.clone()).collect();
                self.music.remove(&uris);
                self.picks.clear();
                self.say(&match &tracks[..] {
                    [one] => tf!("{} salió de Tu música. El archivo sigue en tu PC.", one.name),
                    all => tf!("{} canciones salieron de Tu música. Los archivos siguen en tu PC.", all.len()),
                });
                self.save_own();
            }
            _ => {}
        }
    }

    fn save_own(&mut self) {
        if let Err(e) = self.music.save() {
            self.say(&tf!("No pude guardar tu música: {}", e));
        }
        self.refresh_own();
        self.settled = Some(Instant::now());
    }

    pub fn refresh_own(&mut self) {
        if self.view.place.source == Some(Source::Own) {
            self.view.tracks = self.music.tracks();
            self.view.total = self.view.tracks.len();
        }
    }

    /// Pide archivos o una carpeta y los lee.
    fn add_own(&mut self, folder: bool) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        // Hilo propio: el explorador puede quedar abierto un buen rato, y leer muchos tarda.
        std::thread::spawn(move || {
            let owner = windows::Win32::Foundation::HWND(crate::sys::main_window());
            let paths = if folder {
                let near = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Music").join("x");
                crate::instalador::choose_folder(owner, &near, tr("¿En qué carpeta está tu música?")).map(|f| musica::within(&f))
            } else {
                crate::sys::choose_music()
            };
            let Some(paths) = paths else { return post(|app| app.choosing = false) };
            let all = paths.len();
            post(move |app| {
                app.choosing = false;
                app.reading_own = Some((0, all));
            });
            let mut told = Instant::now();
            let mut songs = Vec::new();
            for (i, path) in paths.iter().enumerate() {
                songs.extend(musica::read(path));
                if told.elapsed() > Duration::from_millis(300) {
                    told = Instant::now();
                    post(move |app| app.reading_own = Some((i, all)));
                }
            }
            post(move |app| {
                app.reading_own = None;
                let read = songs.len();
                let new = app.music.add(songs);
                app.say(&match (new, read) {
                    (0, 0) => tr("Ahí no encontré música que pueda abrir.").to_owned(),
                    (0, _) => tr("Esas canciones ya estaban en Tu música.").to_owned(),
                    (1, _) => tr("Se agregó una canción a Tu música").to_owned(),
                    (n, _) => tf!("Se agregaron {} canciones a Tu música", n),
                });
                if new > 0 {
                    app.save_own();
                }
            });
        });
    }

    /// Cambia la carátula de una canción propia.
    pub fn paint_own(&mut self, uri: &str, photo: &crate::foto::Photo) {
        let Some(url) = self.music.paint(uri, &photo.jpeg) else {
            return self.say(tr("No pude guardar esa imagen."));
        };
        let here = |t: &&mut Track| t.uri == uri;
        for track in self.playing_own.iter_mut().flat_map(|p| &mut p.list).filter(here) {
            track.cover.clone_from(&url);
        }
        for item in self.now.queue.iter_mut().chain(&mut self.now.item).filter(|i| i.uri == uri) {
            item.cover.clone_from(&url);
        }
        self.tags.repaint(uri, &url);
        let _ = self.tags.save();
        self.say(tr("Cambiaste la carátula"));
        self.save_own();
    }

    // ---------- Reproducir ----------

    pub fn is_own_playing(&self) -> bool {
        self.playing_own.is_some()
    }

    /// Hace sonar estas canciones propias desde la `i`.
    pub fn play_own(&mut self, list: Vec<Track>, i: usize) {
        if list.get(i).is_none() {
            return;
        }
        // Lo de Spotify se frena antes: nunca suenan juntos.
        if self.playing_own.is_none() {
            if self.now.playing {
                self.order("pause");
            }
            self.away = None;
            self.forget_line();
        }
        let turn = self.own_turn + 1;
        self.playing_own = Some(Playing { list, at: i, turn, broken: 0, since: Instant::now() });
        self.start_own(0, false);
    }

    fn start_own(&mut self, from: u64, rise: bool) {
        self.own_turn += 1;
        let Some(p) = &mut self.playing_own else { return };
        p.turn = self.own_turn;
        let (turn, track) = (p.turn, p.list[p.at].clone());
        let Some(path) = self.music.path(&track.uri) else { return self.heard_own(News::Broken(turn)) };
        let deck = self.deck.get_or_insert_with(|| Deck::new(|news| post(move |app| app.heard_own(news))));
        deck.say(Order::Volume(f32::from(self.now.volume) / 100.));
        deck.say(Order::Blend(fundido::long(self.account.blend)));
        deck.say(Order::Play { path, from, rise, turn });
        self.show_item(Some(item_of(track)));
        self.now.place(from, true);
        self.tell_own_queue();
    }

    fn tell_own_queue(&mut self) {
        if let Some(p) = &self.playing_own {
            self.now.queue = p.list[p.at + 1..].iter().cloned().map(item_of).collect();
        }
    }

    fn heard_own(&mut self, news: News) {
        let turn = match news {
            News::Started(t) | News::Ended(t) | News::Broken(t) | News::Silent(t) => t,
        };
        let Some(p) = self.playing_own.as_mut().filter(|p| p.turn == turn) else { return };
        match news {
            News::Started(_) => {
                p.broken = 0;
                let at = self.now.position_ms();
                self.now.place(at.min(300), true);
            }
            News::Ended(_) if self.now.repeat == Repeat::Track => self.start_own(0, true),
            News::Ended(_) => self.next_own(true),
            News::Broken(_) => {
                p.broken += 1;
                let (all, name) = (p.broken >= p.list.len(), p.list[p.at].name.clone());
                self.say(&tf!("No pude abrir el archivo de {}. ¿Se movió o se borró?", name));
                if all { self.stop_own() } else { self.next_own(false) }
            }
            News::Silent(_) => {
                self.say(tr("Windows no tiene dónde reproducir el sonido."));
                self.stop_own();
            }
        }
    }

    fn next_own(&mut self, rise: bool) {
        let Some(p) = &mut self.playing_own else { return };
        if p.at + 1 < p.list.len() {
            p.at += 1;
        } else if self.now.repeat == Repeat::Context {
            p.at = 0;
        } else {
            return self.stop_own();
        }
        self.ahead = true;
        self.start_own(0, rise);
    }

    /// Terminó la lista: queda la última a la vista, en pausa.
    fn stop_own(&mut self) {
        self.now.place(0, false);
        if let Some(p) = &mut self.playing_own {
            p.turn = 0;
        }
    }

    /// Va a sonar algo de Spotify.
    pub fn leave_own(&mut self) {
        if self.playing_own.take().is_some() {
            self.deck = None;
            self.now.queue.clear();
            self.now.playing = false;
        }
    }

    pub fn toggle_own(&mut self) {
        let Some(p) = &self.playing_own else { return };
        if p.turn == 0 {
            return self.start_own(0, false);
        }
        let on = !self.now.playing;
        if let Some(deck) = &self.deck {
            deck.say(Order::Pause(!on));
        }
        let at = self.now.position_ms();
        self.now.place(at, on);
    }

    pub fn skip_own(&mut self, ahead: bool) {
        let at = self.now.position_ms();
        self.ahead = ahead;
        let Some(p) = &mut self.playing_own else { return };
        if !ahead {
            // Como en cualquier reproductor: primero vuelve al principio.
            if at < 3000 && p.at > 0 {
                p.at -= 1;
            }
            return self.start_own(0, false);
        }
        self.next_own(false);
    }

    /// Va a la canción `i` de la fila.
    pub fn jump_own(&mut self, i: usize) {
        if let Some(p) = &mut self.playing_own
            && p.at + 1 + i < p.list.len()
        {
            p.at += 1 + i;
            self.start_own(0, false);
        }
    }

    pub fn seek_own(&mut self, ms: u64) {
        if self.playing_own.as_ref().is_some_and(|p| p.turn == 0) {
            return self.start_own(ms, false);
        }
        if let Some(deck) = &self.deck {
            deck.say(Order::Seek(ms));
        }
    }

    pub fn volume_own(&mut self, v: u8) {
        self.now.volume = v;
        if let Some(deck) = &self.deck {
            deck.say(Order::Volume(f32::from(v) / 100.));
        }
    }

    pub fn blend_own(&self) {
        if let Some(deck) = &self.deck {
            deck.say(Order::Blend(fundido::long(self.account.blend)));
        }
    }

    /// Cambia lo que sigue.
    pub fn line_own(&mut self, items: &[crate::player::Item]) {
        if let Some(p) = &mut self.playing_own {
            p.list.truncate(p.at + 1);
            p.list.extend(items.iter().map(as_track));
        }
        self.tell_own_queue();
    }

    pub fn mix_own(&mut self) {
        let Some(p) = &mut self.playing_own else { return };
        mingle(&mut p.list[p.at + 1..]);
        self.tell_own_queue();
    }

    /// Agrega a la fila, si es de la misma clase que lo que suena. Si no, lo explica.
    pub fn enqueue(&mut self, tracks: &[Track]) -> bool {
        let own = self.is_own_playing();
        if tracks.iter().any(|t| is_own(&t.uri) != own) {
            self.say(if own {
                tr("Está sonando tu música: Spotify no permite mezclar sus canciones en esa fila.")
            } else {
                tr("Tu música suena aparte: Spotify no permite mezclarla en su fila.")
            });
            return false;
        }
        if own {
            if let Some(p) = &mut self.playing_own {
                p.list.extend_from_slice(tracks);
            }
            self.tell_own_queue();
            return true;
        }
        if !self.ready() {
            return false;
        }
        tracks.iter().for_each(|t| self.line_up(&t.uri));
        true
    }

    /// Mientras suena música propia, lo que cuenta Soloist no se muestra.
    pub fn own_holds(&mut self, now: &Now) -> bool {
        let Some(p) = &self.playing_own else { return false };
        if now.playing && p.since.elapsed() > Duration::from_secs(5) {
            // Alguien puso algo de Spotify en esta PC desde el teléfono.
            self.leave_own();
            return false;
        }
        let before = std::mem::replace(&mut self.now.phase, now.phase.clone());
        self.now.pid = now.pid;
        if before != self.now.phase {
            self.refresh_setup();
        }
        true
    }
}

/// Las desordena.
pub fn mingle(tracks: &mut [Track]) {
    let mut seed = [0u8; 8];
    let _ = getrandom::fill(&mut seed);
    let mut s = u64::from_le_bytes(seed) | 1;
    for i in (1..tracks.len()).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        tracks.swap(i, (s % (i as u64 + 1)) as usize);
    }
}

/// Los botones para sumar archivos. Devuelve hasta dónde llega.
pub fn row(app: &App, ui: &mut U, x: f32, y: f32, w: f32) -> f32 {
    let th = ui.theme;
    let first = pill(ui, x, y, 44., tr("Agregar canciones"), Some(crate::menu::PLUS), app.music.all.is_empty(), Act::OwnAdd(false));
    pill(ui, x + first + 10., y, 44., tr("Agregar carpeta"), Some(FOLDER), false, Act::OwnAdd(true));
    let mut y = y + 66.;
    if let Some((done, all)) = app.reading_own {
        ui.write(x, y, &tf!("Leyendo archivos: {} de {}", done, all), n(15.), th.t2, w);
        y += 30.;
    }
    y
}
