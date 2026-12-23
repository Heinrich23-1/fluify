//! Textos e íconos: se dibujan una vez en memoria y se copian a una sola textura.

use crate::ui::{ATLAS, Upload};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::core::PCWSTR;

/// Se dibuja al doble y se promedia: bordes suaves y letras en su lugar exacto.
const FINE: i32 = 2;
const MARGIN: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Normal,
    Medium,
    Bold,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub weight: Weight,
    /// Espacio extra entre letras, en partes del tamaño.
    pub track: f32,
}

pub const fn style(size: f32, weight: Weight) -> Style {
    Style { size, weight, track: 0. }
}

#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Lugar en la textura, en píxeles.
    pub at: (u32, u32),
    pub size: (u32, u32),
    /// Ancho del texto sin los márgenes de la imagen.
    pub width: f32,
}

#[derive(Default)]
struct Shelves {
    y: u32,
    rows: Vec<(u32, u32, u32)>,
}

impl Shelves {
    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let (w, h) = (w + 1, h + 1);
        if w > ATLAS {
            return None;
        }
        // Filas de alto parecido, para no desperdiciar lugar.
        let tall = h.next_multiple_of(4);
        if let Some(row) = self.rows.iter_mut().find(|r| r.1 == tall && r.2 + w <= ATLAS) {
            row.2 += w;
            return Some((row.2 - w, row.0));
        }
        if self.y + tall > ATLAS {
            return None;
        }
        self.rows.push((self.y, tall, w));
        self.y += tall;
        Some((0, self.y - tall))
    }
}

pub struct Text {
    dc: HDC,
    fonts: HashMap<(u8, i32), HFONT>,
    kern: [HashMap<(u16, u16), f32>; 3],
    runs: HashMap<u64, Run>,
    shelves: Shelves,
    pub full: bool,
    /// Quedaron dibujos viejos en la placa: se borran para que no asomen al lado de los nuevos.
    pub stale: bool,
}

const FACES: [(&str, i32); 6] = [
    ("Fluify Normal", 400),
    ("Fluify Media", 400),
    ("Fluify Fuerte", 400),
    ("Segoe UI", 400),
    ("Segoe UI", 700),
    ("Segoe UI Emoji", 400),
];

fn key(parts: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

impl Text {
    pub fn new() -> Self {
        let files: [&[u8]; 3] = [
            include_bytes!("../fuentes/Normal.ttf"),
            include_bytes!("../fuentes/Media.ttf"),
            include_bytes!("../fuentes/Fuerte.ttf"),
        ];
        // SAFETY: los archivos son estáticos y el contexto es propio.
        let dc = unsafe {
            for file in files {
                let mut count = 0;
                AddFontMemResourceEx(file.as_ptr().cast(), file.len() as u32, None, &raw mut count);
            }
            let dc = CreateCompatibleDC(None);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00ff_ffff));
            SetTextAlign(dc, TA_BASELINE | TA_LEFT);
            dc
        };
        let mut text = Self {
            dc,
            fonts: HashMap::new(),
            kern: Default::default(),
            runs: HashMap::new(),
            shelves: Shelves::default(),
            full: false, stale: false,
        };
        for face in 0..3u8 {
            text.select(face, 1000);
            // SAFETY: la segunda llamada escribe como mucho los elementos reservados.
            unsafe {
                let count = GetKerningPairsW(dc, None);
                let mut pairs = vec![KERNINGPAIR::default(); count as usize];
                if count > 0 {
                    GetKerningPairsW(dc, Some(&mut pairs));
                }
                text.kern[face as usize] = pairs
                    .iter()
                    .map(|p| ((p.wFirst, p.wSecond), p.iKernAmount as f32 / 1000.))
                    .collect();
            }
        }
        text
    }

    fn select(&mut self, face: u8, px: i32) {
        let font = *self.fonts.entry((face, px)).or_insert_with(|| {
            let (name, weight) = FACES[face as usize];
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            // SAFETY: el nombre termina en cero y vive toda la llamada.
            unsafe {
                CreateFontW(
                    -px,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_TT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    ANTIALIASED_QUALITY,
                    0,
                    PCWSTR(name.as_ptr()),
                )
            }
        });
        // SAFETY: la fuente vive tanto como `self`.
        unsafe { SelectObject(self.dc, font.into()) };
    }

    /// Olvida todo lo dibujado: cambió la escala o se llenó la textura.
    /// Deja en cero toda la hoja, si hace falta.
    pub fn wipe(&mut self, uploads: &mut Vec<Upload>) {
        if std::mem::take(&mut self.stale) {
            let bytes = vec![0; (ATLAS * ATLAS) as usize];
            uploads.push(Upload { texture: 0, layer: 0, at: (0, 0), size: (ATLAS, ATLAS), bytes });
        }
    }

    pub fn clear(&mut self) {
        self.runs.clear();
        self.shelves = Shelves::default();
        self.full = false;
        self.stale = true;
        for font in self.fonts.drain() {
            // SAFETY: se elige otra fuente antes de borrar las propias.
            unsafe {
                SelectObject(self.dc, GetStockObject(SYSTEM_FONT));
                let _ = DeleteObject(font.1.into());
            }
        }
    }

    /// Parte el texto según qué fuente sabe dibujar cada letra.
    fn pieces(&mut self, text: &[u16], weight: Weight, px: i32) -> Vec<(u8, usize, usize)> {
        let face = weight as u8;
        self.select(face, px);
        let mut glyphs = vec![0u16; text.len() + 1];
        let ended: Vec<u16> = text.iter().copied().chain([0]).collect();
        // SAFETY: hay lugar para un dibujo por cada unidad del texto.
        unsafe {
            GetGlyphIndicesW(
                self.dc,
                PCWSTR(ended.as_ptr()),
                text.len() as i32,
                glyphs.as_mut_ptr(),
                GGI_MARK_NONEXISTING_GLYPHS,
            );
        }
        let mut out: Vec<(u8, usize, usize)> = Vec::new();
        for (i, unit) in text.iter().enumerate() {
            let emoji = (0xd83c..=0xd83e).contains(unit)
                || (0xdc00..0xe000).contains(unit) && out.last().is_some_and(|l| l.0 == 5)
                || (0x2600..0x27c0).contains(unit)
                || *unit == 0xfe0f;
            let wanted = if glyphs[i] != 0xffff {
                face
            } else if emoji {
                5
            } else if weight == Weight::Normal {
                3
            } else {
                4
            };
            match out.last_mut() {
                // Un espacio sigue con la fuente anterior, para no cortar palabras árabes.
                Some(last) if last.0 == wanted || *unit == 0x20 => last.2 = i + 1,
                _ => out.push((wanted, i, i + 1)),
            }
        }
        out
    }

    /// Posición de cada letra y ancho total, en píxeles finos.
    fn measure(&mut self, text: &[u16], style: Style, px: i32) -> (Vec<(u8, usize, usize)>, Vec<i32>, i32) {
        let pieces = self.pieces(text, style.weight, px);
        let mut steps = vec![0i32; text.len()];
        let (mut x, mut exact) = (0, 0f32);
        for &(face, from, to) in &pieces {
            self.select(face, px);
            let mut ends = vec![0i32; to - from];
            let mut size = SIZE::default();
            // SAFETY: `ends` tiene un lugar por unidad del tramo.
            unsafe {
                let _ = GetTextExtentExPointW(
                    self.dc,
                    PCWSTR(text[from..].as_ptr()),
                    (to - from) as i32,
                    0,
                    None,
                    Some(ends.as_mut_ptr()),
                    &mut size,
                );
            }
            let mut before = 0;
            for i in from..to {
                let mut step = (ends[i - from] - before) as f32;
                before = ends[i - from];
                if face < 3 {
                    step += style.track * px as f32;
                    if let Some(next) = text.get(i + 1).filter(|_| i + 1 < to)
                        && let Some(k) = self.kern[face as usize].get(&(text[i], *next))
                    {
                        step += k * px as f32;
                    }
                }
                exact += step;
                steps[i] = exact.round() as i32 - x;
                x += steps[i];
            }
        }
        (pieces, steps, x)
    }

    /// Ancho en píxeles de pantalla.
    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let px = (style.size * FINE as f32).round() as i32;
        self.measure(&units, style, px).2 as f32 / FINE as f32
    }

    /// `style.size` ya viene en píxeles de pantalla. Lo que no entra en `max` se corta con “…”.
    pub fn run(&mut self, text: &str, style: Style, max: f32, uploads: &mut Vec<Upload>) -> Run {
        let max = if max.is_finite() { max.round() as i32 * FINE } else { i32::MAX };
        let id = key((text, style.weight, style.size.to_bits(), style.track.to_bits(), max));
        if let Some(run) = self.runs.get(&id) {
            return *run;
        }
        let px = (style.size * FINE as f32).round().max(1.) as i32;
        let mut units: Vec<u16> = text
            .encode_utf16()
            .map(|u| if u < 0x20 { 0x20 } else { u })
            .take(400)
            .collect();
        let (mut pieces, mut steps, mut width) = self.measure(&units, style, px);
        if width > max {
            let room = max - self.measure(&[0x2026], style, px).2;
            let mut x = 0;
            let fits = steps.iter().take_while(|s| { x += **s; x <= room }).count();
            units.truncate(fits);
            while units.last().is_some_and(|u| *u == 0x20 || (0xd800..0xdc00).contains(u)) {
                units.pop();
            }
            units.push(0x2026);
            (pieces, steps, width) = self.measure(&units, style, px);
        }
        let mut run = Run { width: width as f32 / FINE as f32, ..Run::default() };
        if let Some((w, h, gray)) = self.paint(&units, &pieces, &steps, width, style.weight as u8, px) {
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

    fn paint(
        &mut self,
        units: &[u16],
        pieces: &[(u8, usize, usize)],
        steps: &[i32],
        width: i32,
        face: u8,
        px: i32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        if units.is_empty() || width <= 0 {
            return None;
        }
        self.select(face, px);
        let mut m = TEXTMETRICW::default();
        // SAFETY: `m` es válida para escribir; la imagen se borra al final, ya sin usar.
        unsafe {
            let _ = GetTextMetricsW(self.dc, &mut m);
            let even = |n: i32| (n + FINE - 1) / FINE * FINE;
            let w = even(width + 2 * MARGIN * FINE);
            let h = even(m.tmAscent + m.tmDescent + 2 * MARGIN * FINE);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(self.dc, bitmap.into());
            let mut x = MARGIN * FINE;
            for &(face, from, to) in pieces {
                self.select(face, px);
                let _ = ExtTextOutW(
                    self.dc,
                    x,
                    MARGIN * FINE + m.tmAscent,
                    ETO_OPTIONS(0),
                    None,
                    PCWSTR(units[from..].as_ptr()),
                    (to - from) as u32,
                    Some(steps[from..].as_ptr()),
                );
                x += steps[from..to].iter().sum::<i32>();
            }
            let _ = GdiFlush();
            let fine = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize);
            let (sw, sh) = ((w / FINE) as usize, (h / FINE) as usize);
            let mut gray = vec![0u8; sw * sh];
            let k = FINE as usize;
            for (i, out) in gray.iter_mut().enumerate() {
                let (cx, cy) = (i % sw * k, i / sw * k);
                let sum: u32 = (0..k * k)
                    .map(|n| u32::from(fine[((cy + n / k) * w as usize + cx + n % k) * 4 + 1]))
                    .sum();
                *out = (sum / (k * k) as u32) as u8;
            }
            SelectObject(self.dc, old);
            let _ = DeleteObject(bitmap.into());
            Some((sw as u32, sh as u32, gray))
        }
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

/// El logo: un círculo partido por una onda. La onda es más gruesa cuando es chico.
fn trace_logo(px: u32) -> Option<Vec<u8>> {
    let mut map = tiny_skia::Pixmap::new(px, px)?;
    let paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    let fit = tiny_skia::Transform::from_scale(px as f32 / 512., px as f32 / 512.);
    let mut b = tiny_skia::PathBuilder::new();
    b.push_circle(256., 256., 252.);
    map.fill_path(&b.finish()?, &paint, tiny_skia::FillRule::Winding, fit, None);
    let mut b = tiny_skia::PathBuilder::new();
    b.move_to(-20., 300.);
    b.cubic_to(90., 170., 180., 200., 256., 256.);
    b.cubic_to(332., 312., 420., 340., 532., 212.);
    let cut = tiny_skia::Paint { blend_mode: tiny_skia::BlendMode::DestinationOut, ..paint };
    let stroke = tiny_skia::Stroke { width: if px <= 40 { 62. } else { 48. }, ..Default::default() };
    map.stroke_path(&b.finish()?, &cut, &stroke, fit, None);
    Some(map.pixels().iter().map(|p| p.alpha()).collect())
}

pub const LOGO: &str = "logo";

fn trace(path: &str, px: u32, line: f32) -> Option<Vec<u8>> {
    use kurbo::PathEl::*;
    if path == LOGO {
        return trace_logo(px);
    }
    let mut b = tiny_skia::PathBuilder::new();
    let f = |p: kurbo::Point| (p.x as f32, p.y as f32);
    for el in kurbo::BezPath::from_svg(path).ok()? {
        match el {
            MoveTo(p) => b.move_to(f(p).0, f(p).1),
            LineTo(p) => b.line_to(f(p).0, f(p).1),
            QuadTo(a, p) => b.quad_to(f(a).0, f(a).1, f(p).0, f(p).1),
            CurveTo(a, c, p) => b.cubic_to(f(a).0, f(a).1, f(c).0, f(c).1, f(p).0, f(p).1),
            ClosePath => b.close(),
        }
    }
    let shape = b.finish()?;
    let mut map = tiny_skia::Pixmap::new(px, px)?;
    let paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
    let fit = tiny_skia::Transform::from_scale(px as f32 / 24., px as f32 / 24.);
    if line > 0. {
        let stroke = tiny_skia::Stroke {
            width: line,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Default::default()
        };
        map.stroke_path(&shape, &paint, &stroke, fit, None);
    } else {
        map.fill_path(&shape, &paint, tiny_skia::FillRule::Winding, fit, None);
    }
    Some(map.pixels().iter().map(|p| p.alpha()).collect())
}
