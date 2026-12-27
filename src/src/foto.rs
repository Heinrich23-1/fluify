//! Imagen nueva para una lista: se abre, se recorta en un cuadrado y se achica.

use crate::idioma::tr;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageDecoder, RgbImage};
use std::path::Path;
use std::sync::Arc;

/// Lado de la imagen que se manda.
const SIDE: u32 = 640;
/// Spotify acepta 256 KB ya en base64, que ocupa un tercio más.
const LIMIT: usize = 256 * 1024 / 4 * 3 - 1024;

#[derive(Clone)]
pub struct Photo {
    /// Achicada, pero todavía con su forma.
    full: Arc<RgbImage>,
    /// Parte que queda: 0 el comienzo, 1 el medio, 2 el final.
    pub part: u8,
    pub jpeg: Arc<Vec<u8>>,
    /// Con este nombre la muestran las portadas.
    pub url: String,
}

impl std::fmt::Debug for Photo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Photo({})", self.url)
    }
}

impl Photo {
    pub fn open(path: &Path) -> Option<Self> {
        Self::new(shrink(read(path)?), 1)
    }

    /// Una imagen que ya está en memoria, recortada al medio y lista para guardar.
    pub fn parse(bytes: &[u8]) -> Option<Vec<u8>> {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
        reader.limits(limits());
        encode(&crop(&shrink(reader.decode().ok()?), 1))
    }

    fn new(full: Arc<RgbImage>, part: u8) -> Option<Self> {
        let jpeg = encode(&crop(&full, part))?;
        let url = crate::covers::keep(&jpeg)?;
        Some(Self { full, part, jpeg: Arc::new(jpeg), url })
    }

    /// La misma foto, con otra parte a la vista.
    pub fn framed(&self, part: u8) -> Option<Self> {
        Self::new(self.full.clone(), part)
    }

    /// Nombres de las partes para elegir. Una foto cuadrada entra entera.
    pub fn parts(&self) -> Option<[&'static str; 3]> {
        let (w, h) = self.full.dimensions();
        if w.abs_diff(h) < SIDE / 40 {
            None
        } else if w > h {
            Some([tr("Izquierda"), tr("Centro"), tr("Derecha")])
        } else {
            Some([tr("Arriba"), tr("Centro"), tr("Abajo")])
        }
    }
}

fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits
}

fn read(path: &Path) -> Option<DynamicImage> {
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    reader.limits(limits());
    let mut decoder = reader.into_decoder().ok()?;
    // Los teléfonos guardan la foto acostada y anotan cómo girarla.
    let turn = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turn) = turn {
        image.apply_orientation(turn);
    }
    Some(image)
}

/// Lleva el lado corto a la medida final. Lo transparente queda sobre negro.
fn shrink(image: DynamicImage) -> Arc<RgbImage> {
    let k = f64::from(SIDE) / f64::from(image.width().min(image.height()).max(1));
    let size = |n: u32| ((f64::from(n) * k).round() as u32).clamp(SIDE, SIDE * 4);
    let (w, h) = (size(image.width()), size(image.height()));
    let small = image.resize_to_fill(w, h, FilterType::Triangle);
    if !small.color().has_alpha() {
        return Arc::new(small.into_rgb8());
    }
    let clear = small.into_rgba8();
    Arc::new(RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = clear.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| (u16::from(c) * u16::from(a) / 255) as u8))
    }))
}

fn crop(full: &RgbImage, part: u8) -> RgbImage {
    let (w, h) = full.dimensions();
    let at = |free: u32| free * u32::from(part.min(2)) / 2;
    imageops::crop_imm(full, at(w - SIDE), at(h - SIDE), SIDE, SIDE).to_image()
}

/// Baja la calidad hasta que Spotify la acepte.
fn encode(image: &RgbImage) -> Option<Vec<u8>> {
    [90, 80, 65, 50, 35, 20].into_iter().find_map(|quality| {
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, quality).encode_image(image).ok()?;
        (out.len() <= LIMIT).then_some(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorta_la_parte_elegida() {
        let tall = RgbImage::from_fn(300, 900, |_, y| image::Rgb([(y / 300) as u8 * 100, 0, 0]));
        let full = shrink(tall.into());
        assert_eq!(full.dimensions(), (640, 1920));
        for part in 0..3 {
            assert_eq!(crop(&full, part).get_pixel(320, 320).0, [part * 100, 0, 0]);
        }
    }

    #[test]
    fn la_peor_foto_entra_en_lo_que_acepta_spotify() {
        // Ruido puro: lo que peor comprime.
        let mut seed = 7u32;
        let noise = RgbImage::from_fn(SIDE, SIDE, |_, _| {
            image::Rgb([(); 3].map(|()| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            }))
        });
        let jpeg = encode(&noise).unwrap();
        assert!(jpeg.len().div_ceil(3) * 4 <= 256 * 1024);
    }

    #[test]
    fn lo_transparente_queda_negro() {
        let clear = image::RgbaImage::from_pixel(700, 700, image::Rgba([255, 255, 255, 0]));
        assert_eq!(shrink(clear.into()).get_pixel(5, 5).0, [0, 0, 0]);
    }
}
