//! La salida de audio de Linux. ALSA está en todos, y con PipeWire o PulseAudio pasa por ellos.

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, Result, ValueOr};

/// En Linux no hay nada que preparar en cada hilo.
pub struct Ready;

impl Ready {
    pub fn new() -> Self {
        Self
    }
}

/// La salida de audio, en dos canales de 32 bits.
pub struct Output {
    out: PCM,
    /// Cuadros que entran en total.
    pub room: u32,
}

impl Output {
    pub fn open(rate: u32) -> Result<Self> {
        let out = PCM::new("default", Direction::Playback, true)?;
        {
            let how = HwParams::any(&out)?;
            how.set_channels(2)?;
            how.set_rate_resample(true)?;
            how.set_rate(rate, ValueOr::Nearest)?;
            how.set_format(Format::float())?;
            how.set_access(Access::RWInterleaved)?;
            how.set_buffer_time_near(150_000, ValueOr::Nearest)?;
            out.hw_params(&how)?;
        }
        let (room, _) = out.get_params()?;
        {
            // Empieza a sonar con un tercio lleno, para no cortarse apenas arranca.
            let how = out.sw_params_current()?;
            how.set_start_threshold(room as i64 / 3)?;
            out.sw_params(&how)?;
        }
        out.prepare()?;
        Ok(Self { out, room: room as u32 })
    }

    /// Lo que todavía no sonó de lo ya entregado.
    pub fn waiting(&self) -> Result<u32> {
        let free = match self.out.avail_update() {
            Ok(free) => free,
            // Se quedó sin nada para sonar, o la PC se durmió: se sigue desde cero.
            Err(e) => {
                self.out.try_recover(e, true)?;
                self.out.avail_update()?
            }
        };
        let left = (i64::from(self.room) - free as i64).max(0) as u32;
        // Lo último de una canción puede no alcanzar para que arranque sola.
        if left > 0 && self.out.state() == alsa::pcm::State::Prepared && left < self.room / 3 {
            let _ = self.out.start();
        }
        Ok(left)
    }

    pub fn give(&self, sound: &[f32]) -> Result<()> {
        let io = self.out.io_f32()?;
        let mut rest = sound;
        while !rest.is_empty() {
            match io.writei(rest) {
                Ok(0) => break,
                Ok(done) => rest = &rest[done * 2..],
                // Ya no hay lugar: `waiting` lo tiene en cuenta en la próxima vuelta.
                Err(e) if e.errno() == libc::EAGAIN => std::thread::sleep(std::time::Duration::from_millis(3)),
                Err(e) => self.out.try_recover(e, true)?,
            }
        }
        Ok(())
    }

    pub fn hold(&self, still: bool) {
        // Algunas salidas no saben hacer una pausa: ahí termina de sonar lo entregado.
        let _ = self.out.pause(still);
    }

    /// Olvida lo que faltaba sonar.
    pub fn empty(&self, _still: bool) {
        let _ = self.out.drop();
        let _ = self.out.prepare();
    }
}
