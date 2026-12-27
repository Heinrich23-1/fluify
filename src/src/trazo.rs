//! Lo que comparten los textos en Windows y en Linux: estilos, dónde va cada dibujo en la
//! textura, y los íconos.

use crate::ui::ATLAS;
use std::hash::{Hash, Hasher};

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
pub struct Shelves {
    y: u32,
    rows: Vec<(u32, u32, u32)>,
}

impl Shelves {
    pub fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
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

pub fn key(parts: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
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

pub fn trace(path: &str, px: u32, line: f32) -> Option<Vec<u8>> {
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
