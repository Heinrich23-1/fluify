//! Lee el volumen de cada programa en el mezclador de Windows. No hace falta escuchar el audio.

use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::Interface;

/// Lo que este hilo necesita para medir. Vive lo mismo que el programa.
pub fn prepare() {
    // SAFETY: COM se prepara en este hilo.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// El medidor de un programa.
pub struct Meter(IAudioMeterInformation);

impl Meter {
    pub fn find(process: u32) -> Option<Self> {
        session(process)?.cast().ok().map(Self)
    }

    /// El pico más reciente, de 0 a 1.
    pub fn peak(&self) -> Option<f32> {
        // SAFETY: el medidor sigue vivo mientras se guarda.
        unsafe { self.0.GetPeakValue() }.ok()
    }
}

/// El control de sonido de ese programa en el mezclador de Windows.
fn session(process: u32) -> Option<IAudioSessionControl> {
    let all = sessions(process);
    // SAFETY: llamada COM común.
    let active = all.iter().position(|s| unsafe { s.GetState() } == Ok(AudioSessionStateActive));
    all.into_iter().nth(active.unwrap_or(0))
}

/// Todos los suyos: puede haber uno en cada salida de audio.
pub fn sessions(process: u32) -> Vec<IAudioSessionControl> {
    let mut found = Vec::new();
    // SAFETY: llamadas COM comunes; cada objeto se libera solo.
    unsafe {
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(|all| all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)) else {
            return found;
        };
        for d in 0..devices.GetCount().unwrap_or(0) {
            let Ok(sessions) = devices.Item(d).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else {
                continue;
            };
            for i in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(i) else { continue };
                if session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()).is_ok_and(|p| p == process) {
                    found.push(session);
                }
            }
        }
    }
    found
}
