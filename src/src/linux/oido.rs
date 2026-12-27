//! Lee el volumen de cada programa. PulseAudio y PipeWire dejan escuchar la salida de uno solo, y
//! acá alcanza con el pico: el sonido no se guarda. Si faltan `pactl` o `parec`, no hay ondas.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Con pocas mediciones por segundo alcanza para el pico.
const RATE: usize = 8000;

pub fn prepare() {}

/// El medidor de un programa.
pub struct Meter {
    ear: Child,
    /// El pico desde la última consulta.
    top: Arc<AtomicU32>,
    lost: Arc<AtomicBool>,
}

impl Meter {
    pub fn find(process: u32) -> Option<Self> {
        let mut ask = Command::new("pactl");
        ask.args(["list", "sink-inputs"]).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null());
        crate::sys::clean(&mut ask);
        let said = ask.output().ok()?;
        let stream = streams(&String::from_utf8_lossy(&said.stdout), process).into_iter().next()?;
        let mut listen = Command::new("parec");
        listen
            .arg(format!("--monitor-stream={stream}"))
            .args(["--format=s16le", "--channels=1", "--latency-msec=30", "--client-name=Fluify"])
            .arg(format!("--rate={RATE}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        crate::sys::clean(&mut listen);
        crate::sys::hide_console(&mut listen);
        let mut ear = listen.spawn().ok()?;
        let mut sound = ear.stdout.take()?;
        let (top, lost) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (to, over) = (top.clone(), lost.clone());
        std::thread::spawn(move || {
            // Unos 15 milésimos de segundo por vez.
            let mut part = [0u8; RATE / 66 * 2];
            while sound.read_exact(&mut part).is_ok() {
                let peak = part.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap_or(0);
                to.fetch_max(u32::from(peak), Ordering::Relaxed);
            }
            over.store(true, Ordering::Relaxed);
        });
        Some(Self { ear, top, lost })
    }

    /// El pico desde la última vez, de 0 a 1.
    pub fn peak(&self) -> Option<f32> {
        (!self.lost.load(Ordering::Relaxed)).then(|| self.top.swap(0, Ordering::Relaxed) as f32 / 32768.)
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        let _ = self.ear.kill();
        let _ = self.ear.wait();
    }
}

/// Los números con los que `pactl` nombra lo que suena de ese programa.
pub fn streams(list: &str, process: u32) -> Vec<u32> {
    let wanted = format!("application.process.id = \"{process}\"");
    list.split("Sink Input #").skip(1).filter(|part| part.contains(&wanted)).filter_map(|part| part.lines().next()?.trim().parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn encuentra_lo_que_suena_de_un_programa() {
        let list = "Sink Input #41\n\tDriver: x\n\t\tapplication.process.id = \"12\"\n\nSink Input #57\n\t\tapplication.process.id = \"123\"\n";
        assert_eq!(super::streams(list, 123), [57]);
        assert_eq!(super::streams(list, 12), [41]);
        assert!(super::streams(list, 1).is_empty());
    }
}
