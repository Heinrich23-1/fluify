//! Abre los archivos de música propios: lee sus datos y los convierte en sonido.

use std::fs::File;
use std::path::Path;
use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey, StandardVisualKey};
use symphonia::core::probe::{Hint, ProbeResult};
use symphonia::core::units::Time;

/// Los que se pueden abrir.
pub const KINDS: [&str; 7] = ["mp3", "m4a", "flac", "wav", "ogg", "oga", "aac"];

pub fn known(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
}

fn probe(path: &Path) -> Option<ProbeResult> {
    let source = MediaSourceStream::new(Box::new(File::open(path).ok()?), Default::default());
    let mut hint = Hint::new();
    if let Some(kind) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(&kind.to_lowercase());
    }
    let format = FormatOptions { enable_gapless: true, ..Default::default() };
    symphonia::default::get_probe().format(&hint, source, &format, &MetadataOptions::default()).ok()
}

/// Lo que el archivo cuenta de la canción.
#[derive(Default, Debug)]
pub struct Info {
    pub name: String,
    pub artists: String,
    pub album: String,
    pub ms: u64,
    pub cover: Option<Vec<u8>>,
}

pub fn info(path: &Path) -> Option<Info> {
    let mut probed = probe(path)?;
    let mut info = Info::default();
    if let Some(all) = probed.metadata.get()
        && let Some(some) = all.current()
    {
        gather(&mut info, some);
    }
    if let Some(some) = probed.format.metadata().skip_to_latest() {
        gather(&mut info, some);
    }
    if info.name.is_empty() {
        // Sin datos adentro, alcanza con el nombre: "Artista - Canción.mp3".
        let stem = path.file_stem()?.to_string_lossy().replace('_', " ");
        match stem.split_once(" - ") {
            Some((who, name)) if info.artists.is_empty() => (info.artists, info.name) = (who.trim().into(), name.trim().into()),
            _ => info.name = stem.trim().into(),
        }
    }
    info.ms = Tape::from(probed)?.ms;
    Some(info)
}

fn gather(info: &mut Info, some: &MetadataRevision) {
    let mut band = String::new();
    for tag in some.tags() {
        let value = tag.value.to_string();
        let value = value.trim().trim_matches('\0');
        let spot = match tag.std_key {
            Some(StandardTagKey::TrackTitle) => &mut info.name,
            Some(StandardTagKey::Artist) => &mut info.artists,
            Some(StandardTagKey::Album) => &mut info.album,
            Some(StandardTagKey::AlbumArtist) => &mut band,
            _ => continue,
        };
        if spot.is_empty() {
            value.clone_into(spot);
        }
    }
    if info.artists.is_empty() {
        info.artists = band;
    }
    if info.cover.is_none() {
        let front = some.visuals().iter().find(|v| v.usage == Some(StandardVisualKey::FrontCover));
        info.cover = front.or(some.visuals().first()).map(|v| v.data.to_vec());
    }
}

/// Un archivo abierto, que entrega dos canales.
pub struct Tape {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    pub rate: u32,
    pub ms: u64,
}

impl Tape {
    pub fn open(path: &Path) -> Option<Self> {
        Self::from(probe(path)?)
    }

    fn from(probed: ProbeResult) -> Option<Self> {
        let mut format = probed.format;
        let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())?;
        let (id, params) = (track.id, track.codec_params.clone());
        let decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).ok()?;
        let rate = params.sample_rate?;
        let frames = match params.n_frames {
            Some(n) => n,
            None => {
                // No dice cuánto dura: se recorre sin convertirlo y se vuelve al principio.
                let mut end = 0;
                while let Ok(p) = format.next_packet() {
                    if p.track_id() == id {
                        end = p.ts() + p.dur();
                    }
                }
                format.seek(SeekMode::Coarse, SeekTo::TimeStamp { ts: 0, track_id: id }).ok()?;
                end
            }
        };
        let ms = match params.time_base {
            Some(base) => {
                let t = base.calc_time(frames);
                t.seconds * 1000 + (t.frac * 1000.) as u64
            }
            None => frames * 1000 / u64::from(rate),
        };
        Some(Self { format, decoder, track: id, rate, ms })
    }

    /// Las muestras que siguen, izquierda y derecha intercaladas. Nada al terminar.
    pub fn next(&mut self) -> Option<Vec<f32>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => return None,
            };
            if packet.track_id() != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(sound) => return Some(stereo(sound)),
                // Un pedazo dañado se saltea.
                Err(Error::DecodeError(_)) => {}
                Err(_) => return None,
            }
        }
    }

    /// Va a ese momento. Devuelve a cuál llegó.
    pub fn seek(&mut self, ms: u64) -> Option<u64> {
        let to = SeekTo::Time { time: Time::new(ms / 1000, (ms % 1000) as f64 / 1000.), track_id: Some(self.track) };
        self.format.seek(SeekMode::Coarse, to).ok()?;
        self.decoder.reset();
        Some(ms)
    }
}

fn stereo(sound: AudioBufferRef) -> Vec<f32> {
    let spec = *sound.spec();
    let count = spec.channels.count();
    let mut all = SampleBuffer::<f32>::new(sound.capacity() as u64, spec);
    all.copy_interleaved_ref(sound);
    match count {
        2 => all.samples().to_vec(),
        1 => all.samples().iter().flat_map(|s| [*s, *s]).collect(),
        // Con más parlantes, el del medio va a los dos lados.
        _ => all.samples().chunks_exact(count).flat_map(|f| [f[0] * 0.7 + f[2] * 0.5, f[1] * 0.7 + f[2] * 0.5]).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Medio segundo de un tono, a 8000 por segundo y un canal.
    fn wav(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("{} {name}.wav", std::process::id()));
        let data: Vec<u8> = (0..4000).flat_map(|i| (((i as f32 * 0.3).sin() * 9000.) as i16).to_le_bytes()).collect();
        let mut all = b"RIFF".to_vec();
        all.extend((36 + data.len() as u32).to_le_bytes());
        all.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
        all.extend((data.len() as u32).to_le_bytes());
        all.extend(data);
        std::fs::write(&path, all).unwrap();
        path
    }

    #[test]
    fn abre_un_archivo_y_llega_al_final() {
        let path = wav("Los Nadie - Prueba_uno");
        let info = info(&path).unwrap();
        assert!(info.artists.ends_with("Los Nadie") && info.name == "Prueba uno", "{info:?}");
        assert_eq!(info.ms, 500);
        let mut tape = Tape::open(&path).unwrap();
        let mut all = 0;
        while let Some(some) = tape.next() {
            all += some.len();
        }
        assert_eq!((tape.rate, all), (8000, 8000));
        assert_eq!(tape.seek(250), Some(250));
        assert!(tape.next().is_some());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn reconoce_los_archivos_de_musica() {
        assert!(known(Path::new("a/B.MP3")) && !known(Path::new("a/tapa.jpg")) && !known(Path::new("mp3")));
    }
}
