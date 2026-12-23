//! Mide el volumen real de lo que está sonando, para que las ondas sigan la música.
//! Windows da el pico de cada programa; no hace falta escuchar ni grabar el audio.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::Interface;

/// Mediciones guardadas, de la más nueva a la más vieja.
pub const PAST: usize = 64;
const EVERY: Duration = Duration::from_millis(33);

static ON: AtomicBool = AtomicBool::new(false);
static PROCESS: AtomicU32 = AtomicU32::new(0);
static LEVELS: Mutex<Option<(Instant, [f32; PAST])>> = Mutex::new(None);

/// Sigue a este proceso mientras `on`. Se llama en cada cuadro.
pub fn follow(process: u32, on: bool) {
    static THREAD: Once = Once::new();
    PROCESS.store(process, Ordering::Relaxed);
    ON.store(on && process != 0, Ordering::Relaxed);
    if on && process != 0 {
        THREAD.call_once(|| {
            std::thread::spawn(run);
        });
    }
}

/// Los últimos niveles, de 0 a 1, si se está pudiendo medir.
pub fn levels() -> Option<[f32; PAST]> {
    let last = (*LEVELS.lock().unwrap())?;
    (last.0.elapsed() < Duration::from_millis(400)).then_some(last.1)
}

/// Para las pruebas: los picos de un .wav de 16 bits, como si estuviera sonando.
#[cfg(feature = "simulado")]
fn pretend() -> bool {
    let Some(wav) = std::env::var_os("FLUIFY_PICOS").and_then(|p| std::fs::read(p).ok()) else { return false };
    // Dos canales de 16 bits a 44100: 1470 cuadros cada treintavo de segundo.
    let peaks: Vec<f32> = wav[44..]
        .chunks(1470 * 4)
        .map(|c| c.chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]])).abs() / 32768.).fold(0., f32::max))
        .collect();
    let (mut range, mut past) = (Range::default(), [0.; PAST]);
    for peak in peaks.iter().cycle() {
        push(&mut past, range.level(*peak));
        *LEVELS.lock().unwrap() = ON.load(Ordering::Relaxed).then(|| (Instant::now(), past));
        std::thread::sleep(EVERY);
    }
    true
}

/// Suma un nivel nuevo. Sube de golpe y baja de a poco.
fn push(past: &mut [f32; PAST], level: f32) {
    past.rotate_right(1);
    past[0] = level.max(past[1] * 0.72);
}

fn run() {
    #[cfg(feature = "simulado")]
    if pretend() {
        return;
    }
    // SAFETY: COM se prepara en este hilo, que vive lo mismo que el programa.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut found: Option<(u32, IAudioMeterInformation)> = None;
    let mut searched: Option<Instant> = None;
    let mut heard = Instant::now();
    let mut range = Range::default();
    let mut past = [0.; PAST];
    loop {
        if !ON.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        let process = PROCESS.load(Ordering::Relaxed);
        if found.as_ref().is_some_and(|f| f.0 != process) {
            found = None;
        }
        if found.is_none() {
            if searched.is_some_and(|s| s.elapsed() < Duration::from_secs(2)) {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            searched = Some(Instant::now());
            found = session(process).and_then(|s| s.cast().ok()).map(|meter| (process, meter));
            heard = Instant::now();
            continue;
        }
        // SAFETY: el medidor sigue vivo mientras se guarda.
        let peak = found.as_ref().and_then(|f| unsafe { f.1.GetPeakValue() }.ok());
        match peak {
            Some(p) => {
                if p > 0.0005 {
                    heard = Instant::now();
                }
                push(&mut past, range.level(p));
                // En silencio largo se busca otra vez: pudo cambiar la salida de audio.
                if heard.elapsed() > Duration::from_secs(4) {
                    found = None;
                } else {
                    *LEVELS.lock().unwrap() = Some((Instant::now(), past));
                }
            }
            None => found = None,
        }
        std::thread::sleep(EVERY);
    }
}

/// El control de sonido de ese programa en el mezclador de Windows.
pub fn session(process: u32) -> Option<IAudioSessionControl> {
    // SAFETY: llamadas COM comunes; cada objeto se libera solo.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let devices = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        let mut quiet = None;
        for d in 0..devices.GetCount().ok()? {
            let Some(sessions) = devices
                .Item(d)
                .and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|m| m.GetSessionEnumerator())
                .ok()
            else {
                continue;
            };
            for i in 0..sessions.GetCount().unwrap_or(0) {
                let Some(session) = sessions.GetSession(i).ok() else { continue };
                let same = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()).is_ok_and(|p| p == process);
                if same {
                    if session.GetState() == Ok(AudioSessionStateActive) {
                        return Some(session);
                    }
                    quiet = Some(session);
                }
            }
        }
        quiet
    }
}

/// Lleva el pico a la escala de 0 a 1 de lo que sonó hace poco. Así se mueve igual con
/// el volumen bajo, y también en canciones muy comprimidas, que casi no cambian de nivel.
#[derive(Default)]
struct Range {
    low: f32,
    high: f32,
}

impl Range {
    fn level(&mut self, p: f32) -> f32 {
        self.high = if p > self.high { p } else { self.high + (p - self.high) * 0.008 };
        self.low = if p < self.low { p } else { self.low + (p - self.low) * 0.012 };
        let room = (self.high - self.low).max(self.high * 0.12).max(0.0005);
        ((p - self.low) / room).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_mueve_igual_con_volumen_bajo_o_alto() {
        for volume in [1., 0.05] {
            let mut r = Range::default();
            let mut seen = Vec::new();
            for i in 0..600 {
                // Un golpe cada quince mediciones sobre un sonido muy parejo.
                let p = if i % 15 == 0 { 0.95 } else { 0.7 };
                seen.push(r.level(p * volume));
            }
            let last = &seen[300..];
            assert!(last.iter().any(|v| *v > 0.9) && last.iter().any(|v| *v < 0.35), "{volume}");
        }
        assert_eq!(Range::default().level(0.), 0.);
    }
}
