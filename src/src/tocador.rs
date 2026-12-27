//! Hace sonar los archivos propios, directo en la salida de audio del sistema. Es aparte de
//! Soloist, y nunca suenan los dos juntos.

use crate::archivos::Tape;
use crate::ecualizador::Tone;
use crate::salida::{Output, Ready};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

pub enum Order {
    /// Archivo, desde dónde, si viene de otra canción, y con qué número se avisa.
    Play { path: PathBuf, from: u64, rise: bool, turn: u64 },
    Pause(bool),
    Seek(u64),
    Volume(f32),
    /// Segundos que dura la transición, si hay.
    Blend(Option<f32>),
}

#[derive(Debug, PartialEq)]
pub enum News {
    Started(u64),
    Ended(u64),
    /// No se pudo abrir el archivo.
    Broken(u64),
    /// No hay por dónde sonar.
    Silent(u64),
}

pub struct Deck {
    orders: Sender<Order>,
}

impl Deck {
    pub fn new(tell: impl Fn(News) + Send + 'static) -> Self {
        let (orders, inbox) = channel();
        std::thread::spawn(move || {
            let _ready = Ready::new();
            run(&inbox, &tell);
        });
        Self { orders }
    }

    pub fn say(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

/// Hace sonar algo corto una sola vez, sin tocar lo demás. Sin salida de audio no pasa nada.
pub fn once(rate: u32, make: impl FnOnce() -> Vec<f32> + Send + 'static) {
    std::thread::spawn(move || {
        let _ready = Ready::new();
        let _ = play_once(rate, &make());
    });
}

fn play_once(rate: u32, mut sound: &[f32]) -> Option<()> {
    let output = Output::open(rate).ok()?;
    while !sound.is_empty() {
        let room = output.room.saturating_sub(output.waiting().ok()?) as usize * 2;
        let (now, rest) = sound.split_at(room.min(sound.len()));
        if !now.is_empty() {
            output.give(now).ok()?;
        }
        sound = rest;
        std::thread::sleep(Duration::from_millis(20));
    }
    while output.waiting().ok()? > 0 {
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(())
}

struct Song {
    tape: Tape,
    turn: u64,
    /// Convertido y sin entregar.
    ready: VecDeque<f32>,
    /// Cuadros entregados desde el principio de la canción.
    at: u64,
    rise: bool,
    over: bool,
}

fn run(inbox: &Receiver<Order>, tell: &dyn Fn(News)) {
    let (mut song, mut output): (Option<Song>, Option<(u32, Output)>) = (None, None);
    let (mut still, mut volume, mut blend) = (false, 1f32, None);
    let mut lost = 0;
    let mut tone = Tone::new(crate::ecualizador::RATE);
    loop {
        // Sin nada que hacer se duerme hasta la próxima orden.
        let order = if song.is_none() || still {
            match inbox.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            }
        } else {
            match inbox.recv_timeout(Duration::from_millis(15)) {
                Ok(o) => Some(o),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        match order {
            Some(Order::Play { path, from, rise, turn }) => {
                still = false;
                if let Some((_, o)) = &output {
                    o.empty(false);
                }
                song = Tape::open(&path).map(|mut tape| {
                    let from = if from > 0 { tape.seek(from).unwrap_or(0) } else { 0 };
                    let at = from * u64::from(tape.rate) / 1000;
                    Song { tape, turn, ready: VecDeque::new(), at, rise, over: false }
                });
                lost = 0;
                tell(if song.is_some() { News::Started(turn) } else { News::Broken(turn) });
            }
            Some(Order::Pause(on)) => {
                still = on;
                if let Some((_, o)) = &output {
                    o.hold(on);
                }
            }
            Some(Order::Seek(ms)) => {
                if let Some(s) = &mut song
                    && let Some(to) = s.tape.seek(ms)
                {
                    s.ready.clear();
                    (s.at, s.over, s.rise) = (to * u64::from(s.tape.rate) / 1000, false, false);
                    if let Some((_, o)) = &output {
                        o.empty(still);
                    }
                }
            }
            Some(Order::Volume(v)) => volume = v,
            Some(Order::Blend(b)) => blend = b,
            None => {}
        }
        let Some(s) = song.as_mut().filter(|_| !still) else { continue };
        let rate = s.tape.rate;
        if output.as_ref().is_none_or(|o| o.0 != rate) {
            drop(output.take());
            match Output::open(rate) {
                Ok(o) => (output, lost, tone) = (Some((rate, o)), 0, Tone::new(rate)),
                Err(_) => {
                    // Puede ser un cambio de auriculares: se insiste un rato.
                    lost += 1;
                    if lost > 12 {
                        tell(News::Silent(s.turn));
                        song = None;
                    } else {
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    continue;
                }
            }
        }
        let Some((_, o)) = &output else { continue };
        let Ok(waiting) = o.waiting() else {
            output = None;
            continue;
        };
        let want = (o.room.saturating_sub(waiting) as usize) * 2;
        while s.ready.len() < want && !s.over {
            match s.tape.next() {
                Some(more) => s.ready.extend(more),
                None => s.over = true,
            }
        }
        let count = want.min(s.ready.len()) / 2 * 2;
        if count > 0 {
            let all = s.tape.ms * u64::from(rate) / 1000;
            let mut sound: Vec<f32> = s
                .ready
                .drain(..count)
                .enumerate()
                .map(|(i, v)| {
                    let at = s.at + i as u64 / 2;
                    let seconds = |n: u64| n as f32 / rate as f32;
                    let k = blend.map_or(1., |long| crate::fundido::gain(seconds(all.saturating_sub(at)), s.rise.then(|| seconds(at)), long));
                    // El volumen se oye parejo si va al cuadrado.
                    v * volume * volume * k
                })
                .collect();
            tone.apply(&mut sound);
            if o.give(&sound).is_err() {
                output = None;
                continue;
            }
            s.at += count as u64 / 2;
        } else if s.over && waiting == 0 {
            tell(News::Ended(s.turn));
            song = None;
        }
    }
}
