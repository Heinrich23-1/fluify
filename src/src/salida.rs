//! La salida de audio de Windows.

use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

/// Prepara este hilo para sonar, y lo suelta al terminar.
pub struct Ready(bool);

impl Ready {
    pub fn new() -> Self {
        // SAFETY: COM se prepara en este hilo y se suelta al terminar.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: ya no queda nada de COM vivo en este hilo.
            unsafe { CoUninitialize() };
        }
    }
}

/// La salida de audio, en dos canales de 32 bits.
pub struct Output {
    client: IAudioClient,
    render: IAudioRenderClient,
    /// Cuadros que entran en total.
    pub room: u32,
}

impl Output {
    pub fn open(rate: u32) -> windows::core::Result<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: 3,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        // SAFETY: llamadas COM comunes, con un formato que vive toda la llamada.
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_500_000, 0, &format, None)?;
            let (room, render) = (client.GetBufferSize()?, client.GetService()?);
            client.Start()?;
            Ok(Self { client, render, room })
        }
    }

    /// Lo que todavía no sonó de lo ya entregado.
    pub fn waiting(&self) -> windows::core::Result<u32> {
        // SAFETY: llamada COM común.
        unsafe { self.client.GetCurrentPadding() }
    }

    pub fn give(&self, sound: &[f32]) -> windows::core::Result<()> {
        let frames = (sound.len() / 2) as u32;
        // SAFETY: Windows presta lugar para `frames`, que son `sound.len()` números de 4 bytes.
        unsafe {
            let spot = self.render.GetBuffer(frames)?;
            std::ptr::copy_nonoverlapping(sound.as_ptr(), spot.cast::<f32>(), sound.len());
            self.render.ReleaseBuffer(frames, 0)
        }
    }

    pub fn hold(&self, still: bool) {
        // SAFETY: llamadas COM comunes.
        let _ = unsafe { if still { self.client.Stop() } else { self.client.Start() } };
    }

    /// Olvida lo que faltaba sonar.
    pub fn empty(&self, still: bool) {
        self.hold(true);
        // SAFETY: ya está frenado, como pide Windows.
        let _ = unsafe { self.client.Reset() };
        self.hold(still);
    }
}
