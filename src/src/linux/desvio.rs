//! Desvía el sonido de Soloist en Linux: lo manda a una salida que no se oye y lo lee de ahí.
//! Funciona con PulseAudio y con PipeWire, que atiende las mismas órdenes.

use crate::ecualizador::RATE;
use std::io::{Error, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

const NAME: &str = "fluify_ecualizador";

pub struct Tap {
    module: String,
    /// Cambia cada vez: PulseAudio recuerda a dónde se mandó cada programa, y si apareciera otra
    /// salida con el mismo nombre lo pasaría solo, antes de tiempo.
    name: String,
    ear: Child,
    sound: ChildStdout,
    process: u32,
    looked: Instant,
}

/// En Linux no queda nada por arreglar: la salida de más se saca al abrir.
pub fn owes() -> bool {
    false
}

pub fn mend(_process: u32) {}

fn ask(args: &[&str]) -> Result<String, Error> {
    let mut command = Command::new("pactl");
    command.args(args).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null());
    crate::sys::clean(&mut command);
    let said = command.output()?;
    if !said.status.success() {
        return Err(Error::other("pactl"));
    }
    Ok(String::from_utf8_lossy(&said.stdout).into_owned())
}

/// Manda a la salida muda lo que suene de ese programa. Dice si había algo.
fn take(process: u32, name: &str) -> Result<bool, Error> {
    let streams = crate::oido::streams(&ask(&["list", "sink-inputs"])?, process);
    for stream in &streams {
        // Puede haber terminado recién.
        let _ = ask(&["move-sink-input", &stream.to_string(), name]);
    }
    Ok(!streams.is_empty())
}

impl Tap {
    pub fn open(process: u32) -> Result<Option<Self>, Error> {
        if crate::oido::streams(&ask(&["list", "sink-inputs"])?, process).is_empty() {
            return Ok(None);
        }
        // De una vez que se cerró de golpe.
        for line in ask(&["list", "short", "modules"])?.lines().filter(|l| l.contains(NAME)) {
            let _ = ask(&["unload-module", line.split_whitespace().next().unwrap_or("")]);
        }
        let name = format!("{NAME}_{}", std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_millis()));
        let named = format!("sink_name={name}");
        let rate = format!("rate={RATE}");
        let module = ask(&["load-module", "module-null-sink", &named, &rate, "channels=2", "sink_properties=device.description=Fluify"])?.trim().to_owned();
        let ear = listen(&name);
        let (ear, sound) = match ear {
            Ok(both) => both,
            Err(e) => {
                let _ = ask(&["unload-module", &module]);
                return Err(e);
            }
        };
        let mut tap = Self { module, name, ear, sound, process, looked: Instant::now() };
        // Primero tiene que estar escuchando: si no, el sistema junta hasta dos segundos de sonido
        // antes de pasar nada.
        tap.read(&mut Vec::new()).ok_or(Error::other("parec"))?;
        Ok(Some(tap))
    }

    /// Desde acá lo que suena llega solo por `read`.
    pub fn begin(&mut self) -> Option<()> {
        take(self.process, &self.name).ok().map(|_| ())
    }

    /// Suma lo que haya llegado. Nada si se cortó.
    pub fn read(&mut self, to: &mut Vec<f32>) -> Option<()> {
        // Una canción nueva puede abrir otra salida.
        if self.looked.elapsed() > Duration::from_secs(1) {
            self.looked = Instant::now();
            take(self.process, &self.name).ok()?;
        }
        let mut part = [0u8; RATE as usize / 100 * 8];
        self.sound.read_exact(&mut part).ok()?;
        to.extend(part.chunks_exact(4).map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]])));
        Some(())
    }
}

fn listen(name: &str) -> Result<(Child, ChildStdout), Error> {
    let mut command = Command::new("parec");
    command
        .arg(format!("--device={name}.monitor"))
        .args(["--format=float32le", "--channels=2", "--latency-msec=20", "--client-name=Fluify"])
        .arg(format!("--rate={RATE}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::sys::clean(&mut command);
    crate::sys::hide_console(&mut command);
    let mut ear = command.spawn()?;
    let sound = ear.stdout.take().ok_or(Error::other("parec"))?;
    Ok((ear, sound))
}

impl Drop for Tap {
    fn drop(&mut self) {
        // Sin esa salida, el sistema devuelve la música a la de siempre.
        let _ = ask(&["unload-module", &self.module]);
        let _ = self.ear.kill();
        let _ = self.ear.wait();
    }
}
