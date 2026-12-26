//! Transición entre canciones. La de Spotify la hace su propio reproductor: Soloist lee al
//! arrancar las mismas preferencias que la app de escritorio, y ahí se le dice cuánto dura.
//! Fluify no mezcla canciones de Spotify; solo las que son archivos de esta PC.

use std::path::Path;
use std::time::Instant;

/// Parte del volumen que corresponde, con lo que falta y lo que pasó en segundos.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn gain(left: f32, passed: Option<f32>, long: f32) -> f32 {
    let down = (left / long).clamp(0., 1.);
    // La entrada es más corta: el comienzo de una canción importa más que el final.
    let up = passed.map_or(1., |p| (p / (long * 0.6)).clamp(0., 1.));
    down.min(up).powf(1.6)
}

/// Un cambio que obliga a reiniciar el reproductor, sin que se oiga un golpe: el volumen baja,
/// el reproductor vuelve en silencio y sube al que estaba.
#[derive(Clone, Copy, Debug)]
pub struct Hush {
    /// El volumen que eligió la persona. Es el que se muestra mientras tanto.
    pub volume: u8,
    pub step: Step,
    pub since: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Down,
    /// Hasta que la canción vuelva a sonar.
    Wait,
    Up,
}

const DOWN: f32 = 0.45;
const UP: f32 = 0.7;

impl Hush {
    pub fn new(volume: u8, step: Step) -> Self {
        Self { volume, step, since: Instant::now() }
    }

    /// El volumen después de esos segundos, y si ya terminó ese paso.
    pub fn at(&self, passed: f32) -> (u8, bool) {
        let part = match self.step {
            Step::Down => 1. - passed / DOWN,
            Step::Wait => 0.,
            Step::Up => passed / UP,
        };
        let part = part.clamp(0., 1.);
        let done = self.step == Step::Down && passed >= DOWN || self.step == Step::Up && passed >= UP;
        // El oído nota más los cambios en lo bajo.
        ((f32::from(self.volume) * part.powf(1.4)).round() as u8, done)
    }
}

const ON: &str = "audio.crossfade_v2";
const TIME: &str = "audio.crossfade.time_v2";
/// Con esta marca Soloist deja de leer esos dos: ya los pasó a los ajustes de la cuenta, y vale
/// lo que diga ahí. Sin ella los vuelve a pasar al arrancar.
const MOVED: &str = "audio.crossfade_migrated_to_ps";

/// El ecualizador de Spotify, que también hace Soloist: si está puesto y las seis bandas, de los
/// graves a los agudos. Spotify no documenta estos nombres.
const EQ_ON: &str = "audio.equalizer_v2";
const EQ_MOVED: &str = "audio.equalizer_migrated_to_ps";
const EQ_BANDS: [&str; 6] = [
    "audio.equalizer.low_shelf_gain_v2",
    "audio.equalizer.low_peak_gain_v2",
    "audio.equalizer.low_mid_peak_gain_v2",
    "audio.equalizer.high_mid_peak_gain_v2",
    "audio.equalizer.high_peak_gain_v2",
    "audio.equalizer.high_shelf_gain_v2",
];

/// Si está puesto, y los decibeles de cada banda.
pub type Bands = (bool, [i8; 6]);

/// Le deja anotado a Soloist cuántos segundos dura el crossfade y el ecualizador, si alguna vez
/// se tocó. Las preferencias de cada cuenta mandan sobre las generales, así que va en todas.
pub fn tell(data: &Path, seconds: Option<u8>, bands: Option<Bands>) {
    let settings = data.join("settings");
    let _ = std::fs::create_dir_all(&settings);
    let users = std::fs::read_dir(settings.join("Users")).into_iter().flatten().flatten().map(|u| u.path().join("prefs")).filter(|p| p.is_file());
    for path in std::iter::once(settings.join("prefs")).chain(users) {
        let old = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            // Si no se entiende no se toca: ahí hay más cosas de Soloist.
            Err(_) => continue,
        };
        let mut new = with(&old, seconds);
        if let Some(bands) = bands {
            new = equal(&new, bands);
        }
        if new != old {
            let _ = crate::store::write(&path, new.as_bytes());
        }
    }
}

/// Cambia esos dos renglones, saca la marca y deja los demás.
fn with(text: &str, seconds: Option<u8>) -> String {
    let ours = |l: &&str| matches!(l.split('=').next().map(str::trim), Some(ON | TIME | MOVED));
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_owned).collect();
    lines.push(format!("{ON}={}", seconds.is_some()));
    // En milisegundos. Menos de un segundo lo apagaría.
    lines.extend(seconds.map(|s| format!("{TIME}={}", u32::from(s.max(1)) * 1000)));
    lines.join("\n") + "\n"
}

/// Lo mismo con los renglones del ecualizador.
fn equal(text: &str, (on, bands): Bands) -> String {
    let ours = |l: &&str| l.split('=').next().map(str::trim).is_some_and(|k| k == EQ_ON || k == EQ_MOVED || EQ_BANDS.contains(&k));
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_owned).collect();
    lines.push(format!("{EQ_ON}={on}"));
    lines.extend(EQ_BANDS.iter().zip(bands).map(|(name, gain)| format!("{name}={gain}")));
    lines.join("\n") + "\n"
}

/// Hasta la 0.6.2 Fluify movía el volumen de Soloist en el mezclador de Windows. Si se cerró a
/// mitad de una bajada, quedó anotado el de verdad: se pone una vez y listo.
#[cfg(windows)]
pub fn mend(process: u32) {
    use windows::Win32::Media::Audio::ISimpleAudioVolume;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::Interface;
    let note = crate::store::data_dir().join("volumen.txt");
    let Some(old) = std::fs::read_to_string(&note).ok().and_then(|t| t.trim().parse::<f32>().ok()) else { return };
    std::thread::spawn(move || {
        // SAFETY: COM se prepara en este hilo, que es el único que usa el control.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if let Some(volume) = crate::oido::session(process).and_then(|s| s.cast::<ISimpleAudioVolume>().ok())
            // SAFETY: ídem.
            && unsafe { volume.SetMasterVolume(old.clamp(0., 1.), std::ptr::null()) }.is_ok()
        {
            let _ = std::fs::remove_file(note);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_corte_baja_y_vuelve_al_mismo_volumen() {
        let down = Hush::new(60, Step::Down);
        assert_eq!((down.at(0.), down.at(9.)), ((60, false), (0, true)));
        let steps: Vec<u8> = (0..10).map(|i| down.at(i as f32 * 0.05).0).collect();
        assert!(steps.windows(2).all(|p| p[0] >= p[1]), "{steps:?}");
        assert_eq!(Hush::new(60, Step::Wait).at(3.), (0, false));
        let up = Hush::new(60, Step::Up);
        assert_eq!((up.at(0.), up.at(9.)), ((0, false), (60, true)));
    }

    #[test]
    fn baja_al_final_y_sube_al_principio() {
        assert_eq!(gain(30., None, 2.), 1.);
        assert_eq!(gain(0., None, 2.), 0.);
        assert_eq!(gain(30., Some(0.), 2.), 0.);
        assert_eq!(gain(30., Some(1.2), 2.), 1.);
        assert!(gain(1., None, 2.) > gain(0.5, None, 2.));
    }

    #[test]
    fn solo_cambia_lo_suyo() {
        let old = "app.x=\"a=b\"\naudio.crossfade_v2=false\naudio.crossfade.time_v2=3000\naudio.crossfade_migrated_to_ps=true\naudio.gapless_migrated_to_ps=true\n";
        assert_eq!(with(old, Some(5)), "app.x=\"a=b\"\naudio.gapless_migrated_to_ps=true\naudio.crossfade_v2=true\naudio.crossfade.time_v2=5000\n");
        assert_eq!(with(&with(old, Some(5)), None), "app.x=\"a=b\"\naudio.gapless_migrated_to_ps=true\naudio.crossfade_v2=false\n");
        assert_eq!(with(&with("", Some(9)), Some(9)), with("", Some(9)));
    }

    #[test]
    fn el_ecualizador_saca_la_marca() {
        let old = "a=1\naudio.equalizer_v2=false\naudio.equalizer.low_shelf_gain_v2=9\naudio.equalizer_migrated_to_ps=true\n";
        let new = equal(old, (true, [6, 4, 0, -2, 0, -12]));
        assert!(new.starts_with("a=1\naudio.equalizer_v2=true\naudio.equalizer.low_shelf_gain_v2=6\n") && new.ends_with("high_shelf_gain_v2=-12\n"));
        assert!(!new.contains("migrated"));
        assert_eq!(equal(&new, (true, [6, 4, 0, -2, 0, -12])), new);
    }

    #[test]
    fn llega_a_las_preferencias_de_cada_cuenta() {
        let data = std::env::temp_dir().join(format!("fluify-fundido-{}", std::process::id()));
        let user = data.join("settings/Users/ana-user");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("prefs"), "a=1\n").unwrap();
        tell(&data, Some(4), None);
        assert!(std::fs::read_to_string(data.join("settings/prefs")).unwrap().contains("time_v2=4000"));
        assert!(std::fs::read_to_string(user.join("prefs")).unwrap().starts_with("a=1\naudio.crossfade_v2=true"));
        // Sin haber tocado el ecualizador, no se lo nombra.
        assert!(!std::fs::read_to_string(user.join("prefs")).unwrap().contains("equalizer"));
        tell(&data, Some(4), Some((true, [6, 0, 0, 0, 0, -3])));
        assert!(std::fs::read_to_string(user.join("prefs")).unwrap().contains("low_shelf_gain_v2=6\n"));
        std::fs::remove_dir_all(data).unwrap();
    }
}
