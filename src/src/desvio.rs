//! Desvía el sonido de Soloist en Windows. Windows deja escuchar lo que suena de un solo programa,
//! pero siempre después de su volumen en el mezclador, y ese programa sigue sonando. Por eso se lo
//! baja a una parte que no se oye, se escucha eso y se lo sube lo mismo. Es sonido de 32 bits con
//! coma, así que no pierde calidad.

use crate::ecualizador::RATE;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Interface, Ref, Result, implement};

/// A cuánto queda Soloist en el mezclador mientras tanto: 48 decibeles menos.
const LOW: f32 = 1. / 256.;
/// Lo que tarda en llegar el sonido con el volumen nuevo, con margen.
const SETTLE: Duration = Duration::from_millis(90);

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Answer(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Answer_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

pub struct Tap {
    client: IAudioClient,
    packets: IAudioCaptureClient,
    process: u32,
    volumes: Vec<ISimpleAudioVolume>,
    looked: Instant,
    checked: Instant,
    /// Hasta entonces no se deja pasar nada: lo que llega puede venir con el volumen de antes.
    quiet: Instant,
}

/// El volumen que tenía Soloist en el mezclador. Queda anotado por si Fluify se cierra de golpe.
fn note() -> PathBuf {
    crate::store::data_dir().join("volumen.txt")
}

/// Si quedó un volumen por devolver.
pub fn owes() -> bool {
    note().exists()
}

/// Lo devuelve, si ya hay a quién.
pub fn mend(process: u32) {
    let volumes = volumes(process);
    if !volumes.is_empty() {
        give_back(&volumes);
    }
}

fn before() -> f32 {
    std::fs::read_to_string(note()).ok().and_then(|t| t.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.).clamp(0., 1.)
}

fn put(volume: &ISimpleAudioVolume, to: f32) -> bool {
    // SAFETY: llamada COM común.
    unsafe { volume.SetMasterVolume(to, std::ptr::null()) }.is_ok()
}

fn give_back(volumes: &[ISimpleAudioVolume]) {
    let to = before();
    let mut fine = false;
    for k in [0.1f32, 0.3, 0.6, 1.] {
        for v in volumes {
            fine |= put(v, to * k);
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    if fine {
        let _ = std::fs::remove_file(note());
    }
}

fn volumes(process: u32) -> Vec<ISimpleAudioVolume> {
    crate::oido::sessions(process).into_iter().filter_map(|s| s.cast().ok()).collect()
}

impl Tap {
    pub fn open(process: u32) -> Result<Option<Self>> {
        let volumes = volumes(process);
        if volumes.is_empty() {
            return Ok(None);
        }
        let client = listen(process)?;
        // SAFETY: llamadas COM comunes, sobre un cliente ya preparado.
        let packets = unsafe {
            let packets = client.GetService()?;
            client.Start()?;
            packets
        };
        let now = Instant::now();
        Ok(Some(Self { client, packets, process, volumes, looked: now, checked: now, quiet: now }))
    }

    /// Desde acá lo que suena llega solo por `read`.
    pub fn begin(&mut self) -> Option<()> {
        let volumes = &self.volumes;
        // SAFETY: llamada COM común.
        let had = volumes.iter().filter_map(|v| unsafe { v.GetMasterVolume() }.ok()).fold(0., f32::max);
        // Si ya estaba bajo, el de verdad es el que quedó anotado.
        if had > LOW * 1.5 {
            std::fs::write(note(), had.to_string()).ok()?;
            for k in [0.5f32, 0.2, 0.05] {
                volumes.iter().for_each(|v| _ = put(v, had * k));
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        self.lower();
        Some(())
    }

    /// Baja lo que no esté bajo. Mientras hace efecto no pasa nada.
    fn lower(&mut self) {
        self.checked = Instant::now();
        let mut lost = false;
        for v in &self.volumes {
            // SAFETY: llamada COM común.
            match unsafe { v.GetMasterVolume() } {
                Ok(now) if (now - LOW).abs() < LOW * 0.01 => {}
                Ok(_) => {
                    put(v, LOW);
                    self.quiet = Instant::now() + SETTLE;
                }
                Err(_) => lost = true,
            }
        }
        if lost {
            self.look();
        }
    }

    /// Una canción nueva, u otros auriculares, pueden abrir otra sesión.
    fn look(&mut self) {
        self.looked = Instant::now();
        self.volumes = volumes(self.process);
    }

    /// Suma lo que haya llegado. Nada si se cortó.
    pub fn read(&mut self, to: &mut Vec<f32>) -> Option<()> {
        std::thread::sleep(Duration::from_millis(8));
        if self.looked.elapsed() > Duration::from_secs(2) {
            self.look();
            self.lower();
        } else if self.checked.elapsed() > Duration::from_millis(100) {
            self.lower();
        }
        let start = to.len();
        // SAFETY: Windows presta `frames` cuadros de dos números de 4 bytes hasta soltarlos.
        unsafe {
            while self.packets.GetNextPacketSize().ok()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.packets.GetBuffer(&mut data, &mut frames, &mut flags, None, None).ok()?;
                let count = frames as usize * 2;
                if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    to.resize(to.len() + count, 0.);
                } else {
                    to.extend(std::slice::from_raw_parts(data.cast::<f32>(), count).iter().map(|s| s / LOW));
                }
                self.packets.ReleaseBuffer(frames).ok()?;
            }
        }
        let new = &mut to[start..];
        // Más fuerte que el máximo: alguna sesión no está baja todavía.
        if new.iter().any(|s| s.abs() > 1.6) && Instant::now() >= self.quiet {
            self.look();
            self.lower();
            self.quiet = Instant::now() + SETTLE;
        }
        if Instant::now() < self.quiet {
            new.fill(0.);
        }
        Some(())
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: llamada COM común.
        let _ = unsafe { self.client.Stop() };
        self.look();
        give_back(&self.volumes);
    }
}

/// El sonido de ese programa y de los que abra.
fn listen(process: u32) -> Result<IAudioClient> {
    let mut wanted = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let format = WAVEFORMATEX {
        wFormatTag: 3,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 8,
        nBlockAlign: 8,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let mut property = PROPVARIANT::default();
    // SAFETY: `property` solo señala a `wanted`, que vive hasta el final. No se libera como si
    // fuera de Windows: por eso el `forget`.
    unsafe {
        let inside = &mut *property.Anonymous.Anonymous;
        inside.vt = VT_BLOB;
        inside.Anonymous.blob.cbSize = size_of_val(&wanted) as u32;
        inside.Anonymous.blob.pBlobData = (&raw mut wanted).cast();
        let (tell, done) = channel();
        let answer: IActivateAudioInterfaceCompletionHandler = Answer(tell).into();
        let asked = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&property), &answer);
        let answered = asked.map(|a| (done.recv_timeout(Duration::from_secs(5)), a));
        std::mem::forget(property);
        let (came, operation) = answered?;
        if came.is_err() {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        let (mut how, mut client) = (windows::core::HRESULT(0), None);
        operation.GetActivateResult(&mut how, &mut client)?;
        how.ok()?;
        let client: IAudioClient = client.ok_or(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?.cast()?;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 2_000_000, 0, &format, None)?;
        Ok(client)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pedir_el_sonido_de_un_programa_no_rompe_nada() {
        let _ready = crate::salida::Ready::new();
        // Según el Windows puede decir que no, pero tiene que contestar.
        match super::listen(std::process::id()) {
            Ok(_) => println!("sí"),
            Err(e) => println!("no: {e}"),
        }
    }
}
