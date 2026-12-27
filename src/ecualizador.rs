//! El ecualizador de Fluify. El reproductor de Spotify tiene uno, pero en Soloist no lo usa, así
//! que acá se desvía su sonido (`desvio`), se le aplican las seis bandas y suena desde Fluify.
//! Cambia al instante, porque no hay que reiniciar nada. El sonido no se guarda.

use crate::desvio::{self, Tap};
use crate::salida::{Output, Ready};
use std::collections::VecDeque;
use std::f32::consts::{PI, SQRT_2};
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

/// Hercios de cada banda. La primera y la última son estantes: siguen hasta el borde.
const TONES: [f32; 6] = [85., 150., 400., 1000., 2400., 9000.];
/// Muestras por segundo con las que se desvía el sonido.
pub const RATE: u32 = 48000;

static ON: AtomicBool = AtomicBool::new(false);
static GAINS: [AtomicI8; 6] = [const { AtomicI8::new(0) }; 6];
static PROCESS: AtomicU32 = AtomicU32::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
static CLOSING: AtomicBool = AtomicBool::new(false);
static BUSY: Mutex<()> = Mutex::new(());

const IDLE: u8 = 0;
const WORKING: u8 = 1;
const FAILED: u8 = 2;

/// Lo que eligió la persona, y el proceso de Soloist, o cero si no está.
pub fn set(on: bool, bands: [i8; 6], process: u32) {
    static THREAD: Once = Once::new();
    for (to, gain) in GAINS.iter().zip(bands) {
        to.store(gain, Ordering::Relaxed);
    }
    PROCESS.store(process, Ordering::Relaxed);
    ON.store(on, Ordering::Relaxed);
    if process != 0 && (on || desvio::owes()) {
        THREAD.call_once(|| {
            std::thread::spawn(run);
        });
    }
}

/// Si el sonido de Spotify está saliendo por Fluify.
pub fn working() -> bool {
    STATE.load(Ordering::Relaxed) == WORKING
}

/// Si el sistema no deja desviar el sonido.
pub fn failed() -> bool {
    ON.load(Ordering::Relaxed) && STATE.load(Ordering::Relaxed) == FAILED
}

/// Al cerrar: devuelve el sonido como estaba antes de soltar Soloist.
pub fn close() {
    CLOSING.store(true, Ordering::Relaxed);
    let until = Instant::now() + Duration::from_millis(700);
    while Instant::now() < until && BUSY.try_lock().is_err() {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn run() {
    let _ready = Ready::new();
    let mut failures = 0u32;
    while !CLOSING.load(Ordering::Relaxed) {
        let process = PROCESS.load(Ordering::Relaxed);
        if process == 0 {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        if !ON.load(Ordering::Relaxed) {
            STATE.store(IDLE, Ordering::Relaxed);
            failures = 0;
            // De una vez que se cerró de golpe.
            if desvio::owes() {
                desvio::mend(process);
            }
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let _busy = BUSY.lock();
        match Tap::open(process) {
            // Todavía no suena nada.
            Ok(None) => {}
            Ok(Some(tap)) => {
                let since = Instant::now();
                STATE.store(WORKING, Ordering::Relaxed);
                let fine = carry(tap, process).is_some();
                if !fine {
                    report(&format!("se cortó a los {} s", since.elapsed().as_secs()));
                }
                failures = if fine || since.elapsed() > Duration::from_secs(20) { 0 } else { failures + 1 };
            }
            Err(e) => {
                failures += 1;
                report(&format!("no se pudo desviar: {e}"));
            }
        }
        drop(_busy);
        if failures >= 3 {
            STATE.store(FAILED, Ordering::Relaxed);
        }
        std::thread::sleep(Duration::from_millis(if failures >= 3 { 5000 } else { 250 }));
    }
}

/// Deja anotado cómo le fue la última vez, para poder ayudar si en alguna PC no anda.
fn report(text: &str) {
    let _ = std::fs::write(crate::store::data_dir().join("ecualizador.txt"), format!("{text}\n"));
}

/// Lleva el sonido de un lado al otro hasta que se apague el ecualizador o cambie el reproductor.
/// Nada si algo falló.
fn carry(mut tap: Tap, process: u32) -> Option<()> {
    /// Lo que se guarda por adelantado, para no cortarse: 45 milésimos.
    const AHEAD: usize = RATE as usize * 45 / 1000;
    let mut tone = Tone::new(RATE);
    // La salida ya abierta, para que el cambio de una a otra se note lo menos posible.
    let first = Output::open(RATE).ok()?;
    first.give(&vec![0.; AHEAD * 2]).ok()?;
    let mut output = Some(first);
    tap.begin()?;
    let mut line: VecDeque<f32> = VecDeque::new();
    let mut heard = Instant::now();
    let mut sound = Vec::new();
    let mut fade = 0f32;
    let (started, mut top, mut told) = (Instant::now(), 0f32, false);
    loop {
        let stay = ON.load(Ordering::Relaxed) && !CLOSING.load(Ordering::Relaxed) && PROCESS.load(Ordering::Relaxed) == process;
        sound.clear();
        tap.read(&mut sound)?;
        if sound.iter().any(|s| s.abs() > 1e-6) {
            heard = Instant::now();
        }
        top = sound.iter().fold(top, |t, s| t.max(s.abs()));
        if !told && started.elapsed() > Duration::from_secs(6) {
            told = true;
            report(&format!("desviado, pico {top:.3}, salida de {} cuadros", output.as_ref().map_or(0, |o| o.room)));
        }
        // En pausa la salida se suelta, así la placa de sonido descansa.
        if heard.elapsed() > Duration::from_secs(4) {
            output = None;
            line.clear();
            if !stay {
                return Some(());
            }
            continue;
        }
        // Entra y sale de a poco, en 30 milésimos.
        for pair in sound.chunks_exact_mut(2) {
            let step = 1. / (RATE as f32 * 0.03);
            fade = (fade + if stay { step } else { -step }).clamp(0., 1.);
            pair.iter_mut().for_each(|s| *s *= fade);
        }
        tone.apply(&mut sound);
        line.extend(&sound);
        let out = match &output {
            Some(o) => o,
            None if line.len() / 2 < AHEAD && stay => continue,
            None => output.insert(Output::open(RATE).ok()?),
        };
        let waiting = out.waiting().ok()? as usize;
        // Se quedó sin nada, o se fue juntando de más.
        if waiting == 0 && line.len() / 2 < AHEAD && stay {
            continue;
        }
        if line.len() / 2 + waiting > AHEAD * 4 {
            line.drain(..line.len().saturating_sub(AHEAD * 2));
        }
        let count = line.len().min((out.room as usize).saturating_sub(waiting) * 2) / 2 * 2;
        if count > 0 {
            out.give(&line.drain(..count).collect::<Vec<_>>()).ok()?;
        }
        if !stay && (fade <= 0. || heard.elapsed() > Duration::from_millis(200)) {
            let until = Instant::now() + Duration::from_millis(200);
            while out.waiting().is_ok_and(|w| w > 0) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            return Some(());
        }
    }
}

/// Un filtro de los clásicos, de segundo orden.
#[derive(Clone, Copy, Default)]
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    kept: [[f32; 2]; 2],
}

impl Filter {
    fn tune(&mut self, i: usize, gain: f32, rate: f32) {
        let a = 10f32.powf(gain / 40.);
        let w = 2. * PI * TONES[i] / rate;
        let (sin, cos) = w.sin_cos();
        let (b, d) = if i == 0 || i == 5 {
            // El de los agudos es el mismo, en espejo.
            let (cos, side) = if i == 0 { (cos, 1.) } else { (-cos, -1.) };
            let slope = sin / SQRT_2 * 2. * a.sqrt();
            let (up, down) = (a + 1., a - 1.);
            (
                [a * (up - down * cos + slope), side * 2. * a * (down - up * cos), a * (up - down * cos - slope)],
                [up + down * cos + slope, side * -2. * (down + up * cos), up + down * cos - slope],
            )
        } else {
            let wide = sin / 1.8;
            ([1. + wide * a, -2. * cos, 1. - wide * a], [1. + wide / a, -2. * cos, 1. - wide / a])
        };
        self.b = b.map(|v| v / d[0]);
        self.a = [d[1] / d[0], d[2] / d[0]];
    }

    fn pass(&mut self, side: usize, x: f32) -> f32 {
        let z = &mut self.kept[side];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Las seis bandas, para sonido de dos canales.
pub struct Tone {
    rate: f32,
    gains: [f32; 6],
    filters: [Filter; 6],
    /// Cuánto se baja para que no sature.
    calm: f32,
}

impl Tone {
    pub fn new(rate: u32) -> Self {
        Self { rate: rate as f32, gains: [0.; 6], filters: [Filter::default(); 6], calm: 1. }
    }

    /// Aplica lo que esté elegido en este momento.
    pub fn apply(&mut self, sound: &mut [f32]) {
        let on = ON.load(Ordering::Relaxed);
        self.with(sound, std::array::from_fn(|i| if on { f32::from(GAINS[i].load(Ordering::Relaxed)) } else { 0. }));
    }

    fn with(&mut self, sound: &mut [f32], wanted: [f32; 6]) {
        if wanted == [0.; 6] && self.gains == [0.; 6] && self.calm == 1. {
            return;
        }
        // De a tramos cortos, para que al arrastrar una banda no se oigan saltos.
        for part in sound.chunks_mut(256) {
            for (i, want) in wanted.iter().enumerate() {
                let gain = &mut self.gains[i];
                *gain += (want - *gain) * 0.12;
                if (want - *gain).abs() < 0.02 {
                    *gain = *want;
                }
                if *gain != 0. {
                    self.filters[i].tune(i, *gain, self.rate);
                }
            }
            let back = 1. - (-1. / (self.rate * 0.4)).exp();
            for pair in part.chunks_exact_mut(2) {
                for (side, s) in pair.iter_mut().enumerate() {
                    for (filter, gain) in self.filters.iter_mut().zip(self.gains) {
                        if gain != 0. {
                            *s = filter.pass(side, *s);
                        }
                    }
                }
                // Si se pasa del máximo baja todo junto, y vuelve de a poco.
                let top = pair[0].abs().max(pair[1].abs());
                self.calm += (1. - self.calm) * back;
                if self.calm > 0.9999 {
                    self.calm = 1.;
                }
                if top * self.calm > 0.98 {
                    self.calm = 0.98 / top;
                }
                pair.iter_mut().for_each(|s| *s *= self.calm);
            }
        }
        for (filter, gain) in self.filters.iter_mut().zip(self.gains) {
            if gain == 0. {
                filter.kept = Default::default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decibeles que gana un tono de esos hercios.
    fn gain(hz: f32, bands: [f32; 6]) -> f32 {
        let mut tone = Tone::new(RATE);
        let clean: Vec<f32> = (0..RATE).flat_map(|i| [(i as f32 * 2. * PI * hz / RATE as f32).sin() * 0.05; 2]).collect();
        let mut sound = clean.clone();
        tone.with(&mut sound, bands);
        let power = |s: &[f32]| s[RATE as usize..].iter().map(|v| v * v).sum::<f32>();
        10. * (power(&sound) / power(&clean)).log10()
    }

    #[test]
    fn cada_banda_mueve_lo_suyo() {
        for (i, hz) in TONES.into_iter().enumerate() {
            for db in [-12f32, 12.] {
                let mut bands = [0.; 6];
                bands[i] = db;
                // En su centro un estante llega a la mitad; pasado, a todo.
                let hz = match i { 0 => 25., 5 => 17000., _ => hz };
                assert!((gain(hz, bands) - db).abs() < 1.2, "{hz} {db}: {}", gain(hz, bands));
                let far = if i < 3 { 15000. } else { 30. };
                assert!(gain(far, bands).abs() < 0.8, "{hz} en {far}: {}", gain(far, bands));
            }
        }
    }

    #[test]
    fn sin_cambios_no_toca_nada_y_nunca_satura() {
        let clean: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.01).sin() * 0.9).collect();
        let mut sound = clean.clone();
        Tone::new(RATE).with(&mut sound, [0.; 6]);
        assert_eq!(sound, clean);
        Tone::new(RATE).with(&mut sound, [12.; 6]);
        assert!(sound.iter().all(|s| s.abs() <= 0.981));
        assert_ne!(sound, clean);
    }
}
