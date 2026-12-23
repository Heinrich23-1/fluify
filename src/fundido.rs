//! Transición entre canciones de Spotify: la que termina baja de a poco y la que empieza sube.
//! No se pisan: Spotify no permite superponer sus canciones. Se mueve el volumen de Soloist en
//! el mezclador de Windows, así que el volumen que muestra Fluify no cambia.

use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::ISimpleAudioVolume;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Interface;

/// Lo que dura la bajada, según lo elegido.
pub fn long(blend: u8) -> Option<f32> {
    [Some(2.), Some(5.), None][usize::from(blend.min(2))]
}

/// Cuándo termina lo que suena, y cuándo empezó si viene de otra.
#[derive(Clone, Copy, PartialEq)]
pub struct Plan {
    pub process: u32,
    pub ends: Instant,
    pub born: Option<Instant>,
    pub long: f32,
}

static PLAN: (Mutex<Option<Plan>>, Condvar) = (Mutex::new(None), Condvar::new());

/// Parte del volumen que corresponde, con lo que falta y lo que pasó en segundos.
pub fn gain(left: f32, passed: Option<f32>, long: f32) -> f32 {
    let down = (left / long).clamp(0., 1.);
    // La entrada es más corta: el comienzo de una canción importa más que el final.
    let up = passed.map_or(1., |p| (p / (long * 0.6)).clamp(0., 1.));
    down.min(up).powf(1.6)
}

pub fn follow(plan: Option<Plan>) {
    static THREAD: Once = Once::new();
    let (lock, ready) = &PLAN;
    let mut old = lock.lock().unwrap();
    // La posición se calcula de nuevo cada vez: unos milisegundos no son un cambio.
    let near = |a: Instant, b: Instant| a.max(b) - a.min(b) < Duration::from_millis(60);
    let same = match (&*old, &plan) {
        (Some(a), Some(b)) => a.process == b.process && a.long == b.long && near(a.ends, b.ends) && a.born.is_some() == b.born.is_some(),
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    if plan.is_some() {
        THREAD.call_once(|| {
            std::thread::spawn(run);
        });
    }
    *old = plan;
    ready.notify_one();
}

/// Si Fluify se cierra a mitad de una bajada, Windows recordaría ese volumen: queda anotado
/// el de verdad para ponerlo la próxima vez.
fn note() -> std::path::PathBuf {
    crate::store::data_dir().join("volumen.txt")
}

fn run() {
    // SAFETY: COM se prepara en este hilo, que vive lo mismo que el programa.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (lock, ready) = &PLAN;
    let mut found: Option<(u32, ISimpleAudioVolume)> = None;
    let mut looked: Option<Instant> = None;
    let mut base = 1f32;
    let mut last = 1f32;
    loop {
        let plan = *lock.lock().unwrap();
        let now = Instant::now();
        let goal = plan.map_or(1., |p| {
            // Pasó el final y no llegó la siguiente: no se queda muda.
            if now > p.ends + Duration::from_secs(2) {
                return 1.;
            }
            gain((p.ends.saturating_duration_since(now)).as_secs_f32(), p.born.map(|b| now.saturating_duration_since(b).as_secs_f32()), p.long)
        });
        if plan.is_none() && last < 1. {
            // En pausa todavía se oye lo último un instante.
            std::thread::sleep(Duration::from_millis(350));
        }
        if let Some(p) = plan
            && found.as_ref().is_none_or(|f| f.0 != p.process)
            && looked.is_none_or(|l| l.elapsed() > Duration::from_secs(2))
        {
            looked = Some(now);
            found = crate::medidor::session(p.process).and_then(|s| s.cast().ok()).map(|v| (p.process, v));
            last = 1.;
            if let (Some((_, volume)), Some(old)) = (&found, std::fs::read_to_string(note()).ok().and_then(|t| t.trim().parse::<f32>().ok())) {
                // SAFETY: el control sigue vivo mientras se guarda.
                let _ = unsafe { volume.SetMasterVolume(old.clamp(0., 1.), std::ptr::null()) };
                let _ = std::fs::remove_file(note());
            }
        }
        if let Some((_, volume)) = found.as_ref().filter(|_| (goal - last).abs() > 0.004 || goal != last && (goal == 1. || goal == 0.)) {
            if last >= 1. {
                // SAFETY: ídem.
                base = unsafe { volume.GetMasterVolume() }.unwrap_or(1.);
                let _ = crate::store::write(&note(), base.to_string().as_bytes());
            }
            // SAFETY: ídem.
            if unsafe { volume.SetMasterVolume(base * goal, std::ptr::null()) }.is_err() {
                found = None;
            }
            last = goal;
            if goal >= 1. {
                let _ = std::fs::remove_file(note());
            }
        }
        let wait = match plan {
            None if last >= 1. || found.is_none() => Duration::from_secs(3600),
            None => Duration::from_millis(20),
            Some(p) if goal < 1. || p.born.is_some_and(|b| b.elapsed().as_secs_f32() < p.long) => Duration::from_millis(if now > p.ends { 60 } else { 20 }),
            Some(p) => (p.ends.saturating_duration_since(now)).saturating_sub(Duration::from_secs_f32(p.long)).clamp(Duration::from_millis(20), Duration::from_secs(3600)),
        };
        let held = lock.lock().unwrap();
        if *held == plan {
            drop(ready.wait_timeout(held, wait).unwrap());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::gain;

    #[test]
    fn baja_al_final_y_sube_al_principio() {
        assert_eq!(gain(30., None, 2.), 1.);
        assert_eq!(gain(0., None, 2.), 0.);
        assert_eq!(gain(30., Some(0.), 2.), 0.);
        assert_eq!(gain(30., Some(1.2), 2.), 1.);
        assert!(gain(1., None, 2.) > gain(0.5, None, 2.));
    }
}
