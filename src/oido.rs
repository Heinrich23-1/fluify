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
