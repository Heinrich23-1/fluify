//! Textos: se dibujan una vez en memoria y se copian a una sola textura. Lo que las letras de
//! Fluify no tienen, como el japonés, sale de las que haya en el sistema.

use crate::trazo::{Shelves, key, trace};
pub use crate::trazo::{LOGO, Run, Style, Weight, style};
use crate::ui::{ATLAS, Upload};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Wrap};
use std::collections::HashMap;

/// Se dibuja al doble y se promedia: bordes suaves y letras en su lugar exacto.
const FINE: i32 = 2;
const MARGIN: i32 = 2;
/// Más que esto no entra en ninguna pantalla.
const LONGEST: usize = 400;

/// Las letras de Fluify, con su nombre.
const FACES: [(&str, &[u8]); 3] = [
    ("Fluify Normal", include_bytes!("../../fuentes/Normal.ttf")),
    ("Fluify Media", include_bytes!("../../fuentes/Media.ttf")),
    ("Fluify Fuerte", include_bytes!("../../fuentes/Fuerte.ttf")),
];

pub struct Text {
    fonts: FontSystem,
    ink: SwashCache,
    /// Cuánto sube y cuánto baja cada una, en partes del tamaño.
    tall: [(f32, f32); 3],
    runs: HashMap<u64, Run>,
    shelves: Shelves,
    pub full: bool,
    /// Quedaron dibujos viejos en la placa: se borran para que no asomen al lado de los nuevos.
    pub stale: bool,
}

/// El alto con el que Windows mide una letra: así los renglones quedan iguales en los dos.
fn height(file: &[u8]) -> Option<(f32, f32)> {
    let short = |at: usize| Some(u16::from_be_bytes(file.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_be_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
    let table = |name: &[u8]| (0..usize::from(short(4)?)).map(|i| 12 + i * 16).find(|at| file.get(*at..at + 4) == Some(name)).and_then(|at| long(at + 8));
    let (os2, head) = (table(b"OS/2")?, table(b"head")?);
    let em = f32::from(short(head + 18)?);
    Some((f32::from(short(os2 + 74)?) / em, f32::from(short(os2 + 76)?) / em))
}

impl Text {
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        for (_, file) in FACES {
            fonts.db_mut().load_font_data(file.to_vec());
        }
        Self {
            fonts,
            ink: SwashCache::new(),
            tall: FACES.map(|(_, file)| height(file).unwrap_or((0.95, 0.25))),
            runs: HashMap::new(),
            shelves: Shelves::default(),
            full: false,
            stale: false,
        }
    }

    /// Deja en cero toda la hoja, si hace falta.
    pub fn wipe(&mut self, uploads: &mut Vec<Upload>) {
        if std::mem::take(&mut self.stale) {
            let bytes = vec![0; (ATLAS * ATLAS) as usize];
            uploads.push(Upload { texture: 0, layer: 0, at: (0, 0), size: (ATLAS, ATLAS), bytes });
        }
    }

    /// Olvida todo lo dibujado: cambió la escala o se llenó la textura.
    pub fn clear(&mut self) {
        self.runs.clear();
        self.shelves = Shelves::default();
        self.full = false;
        self.stale = true;
    }

    /// Acomoda las letras en un renglón. `px` es el tamaño fino.
    fn line(&mut self, text: &str, style: Style, px: i32) -> Buffer {
        let mut line = Buffer::new(&mut self.fonts, Metrics::new(px as f32, px as f32 * 1.4));
        line.set_wrap(Wrap::None);
        line.set_size(None, None);
        let mut look = Attrs::new().family(Family::Name(FACES[style.weight as usize].0));
        if style.track != 0. {
            look = look.letter_spacing(style.track);
        }
        line.set_text(text, &look, Shaping::Advanced, None);
        line.shape_until_scroll(&mut self.fonts, false);
        line
    }

    fn fine_width(&mut self, text: &str, style: Style, px: i32) -> f32 {
        self.line(text, style, px).layout_runs().next().map_or(0., |r| r.line_w)
    }

    /// Ancho en píxeles de pantalla.
    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        let px = (style.size * FINE as f32).round().max(1.) as i32;
        self.fine_width(text, style, px) / FINE as f32
    }

    /// `style.size` ya viene en píxeles de pantalla. Lo que no entra en `max` se corta con “…”.
    pub fn run(&mut self, text: &str, style: Style, max: f32, uploads: &mut Vec<Upload>) -> Run {
        let max = if max.is_finite() { max.round() * FINE as f32 } else { f32::MAX };
        let id = key((text, style.weight, style.size.to_bits(), style.track.to_bits(), max.to_bits()));
        if let Some(run) = self.runs.get(&id) {
            return *run;
        }
        let px = (style.size * FINE as f32).round().max(1.) as i32;
        let clean = |c: char| if c.is_control() { ' ' } else { c };
        let mut shown: String = text.chars().take(LONGEST).map(clean).collect();
        let mut line = self.line(&shown, style, px);
        let wide = |line: &Buffer| line.layout_runs().next().map_or(0., |r| r.line_w);
        if wide(&line) > max {
            // Los cortes posibles, sin partir una letra de sus acentos.
            let mut cuts: Vec<usize> = line.layout_runs().next().map(|r| r.glyphs.iter().map(|g| g.start).collect()).unwrap_or_default();
            cuts.sort_unstable();
            cuts.dedup();
            let cut_at = |end: usize| format!("{}…", shown[..end].trim_end());
            // El corte más largo que entra.
            let fits = cuts.partition_point(|end| self.fine_width(&cut_at(*end), style, px) <= max);
            shown = cut_at(cuts.get(fits.saturating_sub(1)).copied().unwrap_or(0));
            line = self.line(&shown, style, px);
        }
        let mut run = Run { width: wide(&line) / FINE as f32, ..Run::default() };
        if let Some((w, h, gray)) = self.paint(&line, style.weight, px) {
            match self.shelves.place(w, h) {
                Some(at) => {
                    (run.at, run.size) = (at, (w, h));
                    uploads.push(Upload { texture: 0, layer: 0, at, size: (w, h), bytes: gray });
                }
                None => {
                    self.full = true;
                    return run;
                }
            }
        }
        self.runs.insert(id, run);
        run
    }

    fn paint(&mut self, line: &Buffer, weight: Weight, px: i32) -> Option<(u32, u32, Vec<u8>)> {
        let row = line.layout_runs().next()?;
        if row.line_w <= 0. {
            return None;
        }
        let part = |k: f32| (k * px as f32).round() as i32;
        let (up, down) = self.tall[weight as usize];
        let (up, down) = (part(up), part(down));
        let even = |n: i32| (n + FINE - 1) / FINE * FINE;
        let w = even(row.line_w.ceil() as i32 + 2 * MARGIN * FINE);
        let h = even(up + down + 2 * MARGIN * FINE);
        let mut fine = vec![0u8; (w * h) as usize];
        for glyph in row.glyphs {
            let spot = glyph.physical(((MARGIN * FINE) as f32, 0.), 1.);
            let Some(image) = self.ink.get_image_uncached(&mut self.fonts, spot.cache_key) else { continue };
            let (wide, tall) = (image.placement.width as i32, image.placement.height as i32);
            let (left, top) = (spot.x + image.placement.left, spot.y + MARGIN * FINE + up - image.placement.top);
            for y in 0..tall {
                for x in 0..wide {
                    let (to_x, to_y, at) = (left + x, top + y, (y * wide + x) as usize);
                    if !(0..w).contains(&to_x) || !(0..h).contains(&to_y) {
                        continue;
                    }
                    let ink = match image.content {
                        SwashContent::Mask => image.data[at],
                        // Un emoji de colores: queda en grises, como en Windows, donde es de un solo color.
                        _ => {
                            let p = &image.data[at * 4..at * 4 + 4];
                            let light = (u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10;
                            (light * u32::from(p[3]) / 255) as u8
                        }
                    };
                    let old = &mut fine[(to_y * w + to_x) as usize];
                    *old = (*old).max(ink);
                }
            }
        }
        let (sw, sh, k) = ((w / FINE) as usize, (h / FINE) as usize, FINE as usize);
        let gray = (0..sw * sh)
            .map(|i| {
                let (cx, cy) = (i % sw * k, i / sw * k);
                let sum: u32 = (0..k * k).map(|n| u32::from(fine[(cy + n / k) * w as usize + cx + n % k])).sum();
                (sum / (k * k) as u32) as u8
            })
            .collect();
        Some((sw as u32, sh as u32, gray))
    }

    /// Dibuja un trazo de 24×24 al tamaño pedido. `line` es el grosor, o cero si va relleno.
    pub fn icon(&mut self, path: &'static str, px: u32, line: f32, uploads: &mut Vec<Upload>) -> Run {
        let id = key((path, px, line.to_bits()));
        if let Some(run) = self.runs.get(&id) {
            return *run;
        }
        let Some(at) = self.shelves.place(px, px) else {
            self.full = true;
            return Run::default();
        };
        let bytes = trace(path, px, line).unwrap_or_else(|| vec![0; (px * px) as usize]);
        uploads.push(Upload { texture: 0, layer: 0, at, size: (px, px), bytes });
        let run = Run { at, size: (px, px), width: px as f32 };
        self.runs.insert(id, run);
        run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corta_lo_que_no_entra() {
        let mut text = Text::new();
        let look = style(20., Weight::Bold);
        let (whole, mut out) = (text.width("Jardín eléctrico", look), Vec::new());
        assert!(whole > 100.);
        assert!((text.run("Jardín eléctrico", look, f32::INFINITY, &mut out).width - whole).abs() < 0.1);
        let cut = text.run("Jardín eléctrico", look, 90., &mut out);
        assert!(cut.width <= 90. && cut.width > 60., "{}", cut.width);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|u| u.bytes.iter().any(|b| *b > 200)));
        // Las tres letras traen su alto.
        assert!(FACES.iter().all(|(_, file)| height(file).is_some_and(|(up, down)| up > 0.6 && down > 0.1)));
    }
}
