//! Interfaz inmediata: cada cuadro describe toda la pantalla, y las animaciones se
//! guardan por nombre. Si nada se mueve, no se dibuja ningún cuadro.

use crate::covers::{Loaded, Loader, Request, Tint};
use crate::text::{Run, Style, Text};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const ATLAS: u32 = 2048;
pub const WALL: u32 = 64;

/// Tres tamaños de portada: listas, tarjetas y la que suena.
pub const fn tier_pixels(tier: usize) -> u32 {
    [128, 320, 640][tier]
}
pub const fn tier_slots(tier: usize) -> u32 {
    [96, 20, 3][tier]
}
/// Hasta cuántas puede crecer cada tamaño, si la ventana muestra más.
const MOST: [u32; 3] = [384, 160, 3];
/// Veces que se insiste con una portada que no baja.
const TRIES: u8 = 6;

pub type Color = [f32; 4];

pub const fn rgba(hex: u32) -> Color {
    [
        (hex >> 24) as f32 / 255.,
        (hex >> 16 & 255) as f32 / 255.,
        (hex >> 8 & 255) as f32 / 255.,
        (hex & 255) as f32 / 255.,
    ]
}
pub const fn rgb(hex: u32) -> Color {
    rgba(hex << 8 | 255)
}
pub fn fade(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}
pub fn blend(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    pub fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.right() && p.1 < self.bottom()
    }
    pub fn inset(&self, by: f32) -> Rect {
        rect(self.x + by, self.y + by, self.w - 2. * by, self.h - 2. * by)
    }
    pub fn scaled(&self, k: f32) -> Rect {
        let (cx, cy) = self.center();
        rect(cx - self.w * k / 2., cy - self.h * k / 2., self.w * k, self.h * k)
    }
    pub fn cut(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Quad {
    rect: [f32; 4],
    clip: [f32; 4],
    uv: [f32; 4],
    c1: Color,
    c2: Color,
    p: [f32; 4],
    g: [f32; 4],
    h: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub size: [f32; 2],
    pub mouse: [f32; 2],
    /// Sin uso, saturación, brillo y blanco del fondo de vidrio.
    pub wall: [f32; 4],
}

pub struct Upload {
    pub texture: usize,
    pub layer: u32,
    pub at: (u32, u32),
    pub size: (u32, u32),
    pub bytes: Vec<u8>,
}

/// Curva de tiempo como `cubic-bezier` de CSS.
pub fn curve(c: [f32; 4], t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let at = |a: f32, b: f32, s: f32| 3. * a * s * (1. - s) * (1. - s) + 3. * b * s * s * (1. - s) + s * s * s;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.;
        if at(c[0], c[2], mid) < t { lo = mid } else { hi = mid }
    }
    at(c[1], c[3], (lo + hi) / 2.)
}
pub const OUT: [f32; 4] = [0.16, 1., 0.3, 1.];
pub const OPEN: [f32; 4] = [0.6, 0., 0.15, 1.];

// ---------- Portadas en la placa de video ----------

struct Slot {
    url: String,
    used: u64,
    /// Cuándo llegó la imagen. `None` mientras se baja.
    ready: Option<Instant>,
    failed: bool,
    asked: Instant,
    tries: u8,
}

impl Slot {
    fn new(url: &str, used: u64) -> Self {
        Self { url: url.to_owned(), used, ready: None, failed: false, asked: Instant::now(), tries: 0 }
    }
}

pub struct Covers {
    loader: Loader,
    slots: [Vec<Slot>; 3],
    /// Las que no se pudieron bajar, para que la app busque con qué reemplazarlas.
    pub lost: Vec<String>,
    /// Lugares de cada tamaño, y a cuántos hay que llegar porque no alcanzan.
    room: [u32; 3],
    wanted: [u32; 3],
    /// Hay portadas a la vista que todavía no llegaron.
    waiting: bool,
    pub wall: Option<(String, u32, Instant, Tint)>,
    asked: String,
}

impl Covers {
    pub fn new(loader: Loader) -> Self {
        Self {
            loader,
            slots: Default::default(),
            lost: Vec::new(),
            room: std::array::from_fn(tier_slots),
            wanted: std::array::from_fn(tier_slots),
            waiting: false,
            wall: None,
            asked: String::new(),
        }
    }

    /// Tamaños que necesitan más lugar en la placa de video, y cuánto.
    pub fn growth(&self) -> impl Iterator<Item = (usize, u32)> + use<> {
        let (room, wanted) = (self.room, self.wanted);
        (0..3).filter(move |t| wanted[*t] > room[*t]).map(move |t| (t, wanted[t]))
    }

    /// La placa de video hizo el lugar pedido, o no pudo.
    pub fn grown(&mut self, tier: usize, done: bool) {
        if done { self.room[tier] = self.wanted[tier] } else { self.wanted[tier] = self.room[tier] }
    }

    /// Capa donde está la portada y hace cuánto llegó.
    fn find(&mut self, url: &str, tier: usize, frame: u64) -> Option<(u32, f32)> {
        if url.is_empty() {
            return None;
        }
        let slots = &mut self.slots[tier];
        if let Some(i) = slots.iter().position(|s| s.url == url) {
            let s = &mut slots[i];
            s.used = frame;
            if let Some(t) = s.ready {
                return Some((i as u32, t.elapsed().as_secs_f32()));
            }
            // Falló, o la cola la olvidó: se vuelve a pedir, cada vez más espaciado.
            let pause = if s.failed { 1 << s.tries } else { 2 };
            if s.tries < TRIES {
                self.waiting = true;
                if s.asked.elapsed().as_secs() >= pause {
                    s.tries += u8::from(s.failed);
                    (s.failed, s.asked) = (false, Instant::now());
                    self.order(url, tier);
                }
            }
            return None;
        }
        let fresh = Slot::new(url, frame);
        if slots.len() < self.room[tier] as usize {
            slots.push(fresh);
        } else {
            // La que hace más que no se ve. Las que están en pantalla no se tocan.
            let oldest = slots.iter_mut().min_by_key(|s| s.used)?;
            if oldest.used + 2 > frame {
                self.wanted[tier] = (self.room[tier] * 2).min(MOST[tier]);
                self.waiting = true;
                return None;
            }
            *oldest = fresh;
        }
        self.order(url, tier);
        None
    }

    fn order(&self, url: &str, tier: usize) {
        self.loader.request(
            Request { url: url.to_owned(), size: tier_pixels(tier), tint: false },
            if tier == 0 { 60 } else { 200 },
        );
    }

    /// Pide el fondo difuminado y el color de la portada que suena.
    pub fn backdrop(&mut self, url: &str) {
        if self.asked != url {
            self.asked = url.to_owned();
            if !url.is_empty() {
                self.loader.request(Request { url: url.to_owned(), size: WALL, tint: true }, 200);
            }
        }
    }

    pub fn arrived(&mut self, loaded: Loaded, uploads: &mut Vec<Upload>) {
        let r = loaded.request;
        if r.tint {
            if let (true, Some(bytes), Some(tint)) = (r.url == self.asked, loaded.pixels, loaded.tint) {
                let layer = self.wall.as_ref().map_or(0, |w| 1 - w.1);
                uploads.push(Upload { texture: 4, layer, at: (0, 0), size: (WALL, WALL), bytes });
                self.wall = Some((r.url, layer, Instant::now(), tint));
            }
            return;
        }
        let Some(tier) = (0..3).find(|t| tier_pixels(*t) == r.size) else {
            return;
        };
        if let Some(i) = self.slots[tier].iter().position(|s| s.url == r.url) {
            if let Some(bytes) = loaded.pixels {
                let size = (r.size, r.size);
                uploads.push(Upload { texture: tier + 1, layer: i as u32, at: (0, 0), size, bytes });
                self.slots[tier][i].ready = Some(Instant::now());
            } else {
                self.slots[tier][i].failed = true;
                self.lost.push(r.url);
            }
        }
    }

    /// Una bajada descartada por la cola nunca llega: se vuelve a pedir si se sigue viendo.
    pub fn retry(&mut self, frame: u64) {
        for slots in &mut self.slots {
            for s in slots.iter_mut().filter(|s| s.ready.is_none() && s.used + 2 < frame) {
                s.url.clear();
                s.used = 0;
            }
        }
    }

    /// La placa de video se reinició y perdió las imágenes.
    #[cfg(windows)]
    pub fn forget(&mut self) {
        self.slots = Default::default();
        self.room = std::array::from_fn(tier_slots);
        self.wanted = self.room;
        self.wall = None;
        self.asked.clear();
    }
}

// ---------- Temas ----------

pub struct Theme {
    pub light: bool,
    pub glass: bool,
    pub bg: Color,
    /// Tarjetas y paneles.
    pub sf: Color,
    /// Botones y campos.
    pub s2: Color,
    /// Riel abierto, ventanas flotantes y barra flotante.
    pub rail: Color,
    pub pop: Color,
    pub tx: Color,
    pub t2: Color,
    pub mu: Color,
    pub ln: Color,
    /// Resalte al pasar el mouse y fondo de las barras.
    pub ov: Color,
    pub tr: Color,
    /// Verde y lo que se escribe encima.
    pub g: Color,
    pub on: Color,
    pub sh: Color,
    /// Luz del borde de los vidrios.
    pub rim: Color,
    /// Saturación, brillo y blanco del fondo.
    pub wall: [f32; 3],
}

pub static THEMES: [Theme; 4] = [
    Theme {
        light: false,
        glass: false,
        bg: rgb(0x000000),
        sf: rgb(0x0d0d0d),
        s2: rgb(0x191919),
        rail: rgb(0x0c0c0c),
        pop: rgb(0x121212),
        tx: rgb(0xf5f7f6),
        t2: rgb(0xd6dad8),
        mu: rgb(0xa0a5a2),
        ln: rgba(0xffffff1a),
        ov: rgba(0xffffff17),
        tr: rgba(0xffffff26),
        g: rgb(0x5bea9c),
        on: rgb(0x04140b),
        sh: rgba(0x000000ff),
        rim: rgba(0xffffff29),
        wall: [0.; 3],
    },
    Theme {
        light: true,
        glass: false,
        bg: rgb(0xf3f5f4),
        sf: rgb(0xffffff),
        s2: rgb(0xe6eae8),
        rail: rgb(0xffffff),
        pop: rgb(0xffffff),
        tx: rgb(0x0c100e),
        t2: rgb(0x333b37),
        mu: rgb(0x59625d),
        ln: rgba(0x0000001c),
        ov: rgba(0x00000012),
        tr: rgba(0x00000024),
        g: rgb(0x0a7f49),
        on: rgb(0xffffff),
        sh: rgba(0x00000038),
        rim: rgba(0x0000001f),
        wall: [0.; 3],
    },
    Theme {
        light: false,
        glass: true,
        bg: rgb(0x0a0c0b),
        sf: rgba(0x0000004d),
        s2: rgba(0xffffff1f),
        rail: rgba(0x0c100e8c),
        pop: rgba(0x1015128c),
        tx: rgb(0xffffff),
        t2: rgb(0xe8edea),
        mu: rgb(0xcdd5d1),
        ln: rgba(0xffffff2e),
        ov: rgba(0xffffff24),
        tr: rgba(0xffffff3d),
        g: rgb(0x5bea9c),
        on: rgb(0x04140b),
        sh: rgba(0x00000080),
        rim: rgba(0xffffff8c),
        wall: [1.4, 0.42, 0.],
    },
    Theme {
        light: true,
        glass: true,
        bg: rgb(0xeef1ef),
        sf: rgba(0xffffff85),
        s2: rgba(0xffffff99),
        rail: rgba(0xffffff9c),
        pop: rgba(0xffffffa6),
        tx: rgb(0x070b09),
        t2: rgb(0x1f2823),
        mu: rgb(0x36413b),
        ln: rgba(0x0000001c),
        ov: rgba(0xffffff80),
        tr: rgba(0x0000002b),
        g: rgb(0x0a7f49),
        on: rgb(0xffffff),
        sh: rgba(0x00000038),
        rim: rgba(0xffffffff),
        wall: [1.15, 1.15, 0.6],
    },
];

/// Cuánto dura la onda de un botón líquido, en segundos.
const JOLT: f32 = 1.3;

// ---------- Pintor ----------

#[derive(Clone, Copy)]
struct Clip {
    area: Rect,
    radius: f32,
}

/// Lo que se puede arrastrar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slide {
    Seek,
    Volume,
    /// Transparencia del vidrio y tamaño de la interfaz.
    Glass,
    Size,
    /// Segundos del crossfade.
    Fade,
    /// Una banda del ecualizador. Va de abajo hacia arriba.
    Band(u8),
    /// El borde entre dos columnas de una lista: cuál, desde dónde se mide, cuánto lugar hay para
    /// todas y si está la fecha.
    Column { nth: u8, from: f32, free: f32, dated: bool },
    Scroll(u64),
}

struct Hit<A> {
    area: Rect,
    id: u64,
    act: Option<A>,
    slide: Option<Slide>,
    text: bool,
}

#[derive(Clone, Copy, Default)]
struct Scroll {
    at: f32,
    goal: f32,
    most: f32,
    used: u64,
    area: Rect,
    moved: f32,
    /// En qué orden se dibujó, y cuántos botones había al terminar.
    order: usize,
    hits: usize,
    /// Cuándo la movió una persona.
    handled: Option<Instant>,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Desplazarse con la rueda apretada: la lista avanza según cuánto se aleja el mouse.
#[derive(Clone, Copy)]
pub struct Roam {
    key: u64,
    pub from: (f32, f32),
    pub since: Instant,
    /// Ya se movió: soltar la rueda termina.
    pub moved: bool,
}

/// Cuánto hay que dejar el mouse quieto sobre un ícono para leer qué hace, en segundos.
const PATIENCE: f32 = 0.55;

pub struct Ui<A> {
    pub quads: Vec<Quad>,
    pub cuts: Vec<usize>,
    pub uploads: Vec<Upload>,
    pub text: Text,
    pub covers: Covers,
    pub theme: &'static Theme,
    /// Píxeles por unidad: la escala de Windows.
    pub scale: f32,
    pub w: f32,
    pub h: f32,
    pub mouse: (f32, f32),
    pub inside: bool,
    pub down: bool,
    /// Segundos desde que se abrió.
    pub time: f32,
    pub dt: f32,
    pub frame: u64,
    /// Hace falta otro cuadro enseguida, o uno cada tanto.
    pub moving: bool,
    pub idle: bool,
    /// Sin animaciones: todo salta directo al final.
    pub still: bool,
    /// Menos animaciones: lo que es solo adorno se queda quieto.
    pub calm: bool,
    /// Cuánto se ven los adornos de cada fiesta.
    pub xmas: f32,
    pub new_year: f32,
    /// El adorno se dibuja a 30 cuadros por segundo en vez de 20.
    pub quick: bool,
    /// Transparencia del vidrio: 0 opaco, 0.5 lo normal, 1 casi invisible.
    pub clear: f32,
    jolts: HashMap<u64, Instant>,
    clips: Vec<Clip>,
    alpha: f32,
    zoom: (f32, f32, f32),
    hits: Vec<Hit<A>>,
    /// Zonas con menú de clic derecho, y cuántos botones había al dibujarlas.
    menus: Vec<(Rect, A, usize)>,
    hot: u64,
    pressed: u64,
    anims: HashMap<u64, (f32, u64)>,
    scrolls: HashMap<u64, Scroll>,
    pub slide: Option<(Slide, Rect)>,
    /// Botones que además se pueden arrastrar.
    grips: Vec<(u64, A)>,
    /// Lo que se apretó y todavía puede empezar a arrastrarse, y desde dónde.
    grip: Option<((f32, f32), A)>,
    /// Se está arrastrando algo: solo responden los lugares donde soltarlo.
    pub dragging: bool,
    targets: Vec<(Rect, A)>,
    /// Cuál de esos lugares está bajo el mouse.
    landing: Option<usize>,
    /// Agranda las portadas dentro de su lugar.
    pub crop: f32,
    /// Listas que se están yendo, y desde cuándo.
    pub leaving: Vec<(String, Instant)>,
    /// Cuándo se sacó algo: lo demás se corre a su lugar nuevo.
    settling: Option<(Instant, u64)>,
    slots: HashMap<u64, (Rect, u64)>,
    /// Paneles que había bajo el mouse en el cuadro anterior, por orden de dibujo.
    panels: Vec<usize>,
    pub roam: Option<Roam>,
    /// Botones sin texto: al rato de estar encima se dice qué hacen.
    named: Vec<u64>,
    /// Sobre cuál está el mouse, y desde cuándo.
    rest: (u64, Instant),
    /// Se tocó: no hace falta explicarlo hasta volver.
    hushed: bool,
    telling: bool,
    /// Cuándo se vio la última explicación.
    told: Option<Instant>,
    /// Texto que flota arriba de un punto.
    pub tip: Option<((f32, f32), String)>,
}

pub fn id(parts: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish() | 1
}

impl<A: Clone> Ui<A> {
    pub fn new(loader: Loader) -> Self {
        Self {
            quads: Vec::new(),
            cuts: Vec::new(),
            uploads: Vec::new(),
            text: Text::new(),
            covers: Covers::new(loader),
            theme: &THEMES[0],
            scale: 1.,
            w: 1.,
            h: 1.,
            mouse: (-900., -900.),
            inside: false,
            down: false,
            time: 0.,
            dt: 0.,
            frame: 10,
            moving: false,
            idle: false,
            still: false,
            calm: false,
            xmas: 0.,
            new_year: 0.,
            quick: false,
            clear: 0.5,
            jolts: HashMap::new(),
            clips: Vec::new(),
            alpha: 1.,
            zoom: (1., 0., 0.),
            hits: Vec::new(),
            menus: Vec::new(),
            hot: 0,
            pressed: 0,
            anims: HashMap::new(),
            scrolls: HashMap::new(),
            slide: None,
            grips: Vec::new(),
            grip: None,
            dragging: false,
            targets: Vec::new(),
            landing: None,
            crop: 1.,
            leaving: Vec::new(),
            settling: None,
            slots: HashMap::new(),
            panels: Vec::new(),
            roam: None,
            named: Vec::new(),
            rest: (0, Instant::now()),
            hushed: false,
            telling: false,
            told: None,
            tip: None,
        }
    }

    pub fn begin(&mut self, w: f32, h: f32, dt: f32) {
        if self.text.full {
            self.text.clear();
        }
        self.text.wipe(&mut self.uploads);
        self.frame += 1;
        (self.w, self.h, self.dt) = (w, h, dt);
        self.time += dt;
        self.quads.clear();
        self.cuts.clear();
        self.clips = vec![Clip { area: rect(0., 0., w, h), radius: -1. }];
        (self.alpha, self.zoom) = (1., (1., 0., 0.));
        (self.moving, self.idle, self.quick) = (false, false, false);
        self.jolts.retain(|_, since| since.elapsed().as_secs_f32() < JOLT);
        self.hot = match self.slide {
            Some(_) => self.pressed,
            None if self.dragging || self.roam.is_some() => 0,
            None => self.top().map_or(0, |h| h.id),
        };
        let all = self.hits.iter().enumerate();
        self.panels = all.filter(|(_, h)| h.area.has(self.mouse) && self.panel(h)).map(|(i, _)| i).collect();
        self.hits.clear();
        self.named.clear();
        self.tip = None;
        self.menus.clear();
        self.grips.clear();
        self.landing = self.targets.iter().rposition(|t| t.0.has(self.mouse)).filter(|_| self.inside);
        self.targets.clear();
        if self.dragging {
            self.push_scroll();
        }
        self.push_roam();
        let frame = self.frame;
        self.scrolls.retain(|_, s| s.used + 600 > frame);
        for s in self.scrolls.values_mut() {
            let gap = s.goal - s.at;
            s.at = if gap.abs() < 0.3 { s.goal } else { s.at + gap * (1. - (-16. * dt).exp()) };
            s.moved = if gap.abs() >= 0.3 { 1. } else { (s.moved - dt * 1.2).max(0.) };
            self.moving |= (s.at != s.goal || s.moved > 0.) && s.used + 2 > frame;
        }
    }

    pub fn end(&mut self) {
        let frame = self.frame;
        self.anims.retain(|_, a| a.1 + 2 > frame);
        self.covers.retry(frame);
        self.idle |= std::mem::take(&mut self.covers.waiting);
        self.moving |= self.text.full;
    }

    fn top(&self) -> Option<&Hit<A>> {
        if !self.inside {
            return None;
        }
        self.hits.iter().rev().find(|h| h.area.has(self.mouse))
    }

    // ---------- Mouse ----------

    /// Devuelve la barra que se empezó a arrastrar, si la hay.
    pub fn press(&mut self) -> Option<Slide> {
        (self.down, self.hushed) = (true, true);
        let hit = self.top().map(|h| (h.id, h.slide, h.area));
        self.pressed = hit.map_or(0, |h| h.0);
        self.slide = hit.and_then(|h| Some((h.1?, h.2)));
        let mouse = self.mouse;
        self.grip = self.grips.iter().find(|g| g.0 == self.pressed).map(|g| (mouse, g.1.clone()));
        self.slide.map(|s| s.0)
    }

    /// El mouse se alejó con algo apretado que se puede arrastrar. Ya no cuenta como clic.
    pub fn pull(&mut self) -> Option<A> {
        let from = self.grip.as_ref()?.0;
        if !self.down || (from.0 - self.mouse.0).hypot(from.1 - self.mouse.1) < 7. {
            return None;
        }
        self.pressed = 0;
        self.dragging = true;
        Some(self.grip.take()?.1)
    }

    /// Termina de arrastrar. Devuelve qué hacer en ese lugar, si se puede soltar ahí.
    pub fn drop(&mut self) -> Option<A> {
        (self.down, self.dragging) = (false, false);
        let mouse = self.mouse;
        self.targets.iter().rev().find(|t| t.0.has(mouse)).filter(|_| self.inside).map(|t| t.1.clone())
    }

    /// Al arrastrar cerca del borde de una lista, la lista avanza sola.
    fn push_scroll(&mut self) {
        let mouse = self.mouse;
        let Some(s) = self.scroll_here().and_then(|key| self.scrolls.get_mut(&key)) else { return };
        let edge = 70f32.min(s.area.h * 0.2);
        let near = |gap: f32| (1. - gap / edge).clamp(0., 1.);
        let push = near(s.area.bottom() - mouse.1) - near(mouse.1 - s.area.y);
        s.goal = (s.goal + push * 900. * self.dt).clamp(0., s.most);
        self.moving |= push != 0.;
    }

    /// Empieza a desplazarse con la rueda apretada, si hay una lista larga bajo el mouse.
    pub fn start_roam(&mut self) -> bool {
        let key = self.scroll_here().filter(|key| self.inside && self.scrolls[key].most > 1.);
        self.roam = key.map(|key| Roam { key, from: self.mouse, since: Instant::now(), moved: false });
        self.roam.is_some()
    }

    fn push_roam(&mut self) {
        let Some(roam) = &mut self.roam else { return };
        let Some(s) = self.scrolls.get_mut(&roam.key).filter(|s| s.used + 3 > self.frame) else {
            self.roam = None;
            return;
        };
        self.moving = true;
        let gap = self.mouse.1 - roam.from.1;
        let far = gap.abs() - 12.;
        if far > 0. {
            roam.moved = true;
            let speed = (far.powf(1.45) * 1.6).min(12_000.).copysign(gap);
            s.goal = (s.goal + speed * self.dt).clamp(0., s.most);
            s.at = s.goal;
        }
    }

    pub fn release(&mut self) -> Option<A> {
        self.down = false;
        self.grip = None;
        let pressed = std::mem::take(&mut self.pressed);
        if self.slide.take().is_some() {
            return None;
        }
        let act = self.top().filter(|h| h.id == pressed && h.id != 0).and_then(|h| h.act.clone());
        if act.is_some() {
            self.jolts.insert(pressed, Instant::now());
        }
        act
    }

    /// 1: botón. 2: texto para escribir. 3: desplazarse. 4: cambiar un ancho. 0: nada.
    pub fn cursor(&self) -> u8 {
        if self.roam.is_some() {
            return 3;
        }
        if self.dragging {
            return 1;
        }
        let wide = |s: &Option<Slide>| matches!(s, Some(Slide::Column { .. }));
        if wide(&self.slide.map(|s| s.0)) || self.top().is_some_and(|h| wide(&h.slide)) {
            return 4;
        }
        self.top().map_or(0, |h| if h.text { 2 } else { u8::from(h.act.is_some() || h.slide.is_some()) })
    }

    /// Cambia si el mouse pasó a estar sobre otra cosa.
    pub fn hovered(&self) -> u64 {
        if self.dragging {
            // Cada paso mueve lo que se lleva.
            return id((self.mouse.0 as i32, self.mouse.1 as i32));
        }
        self.top().map_or(0, |h| h.id)
    }

    /// La lista que se ve bajo el mouse: la última que se dibujó, si no la tapa un panel.
    fn scroll_here(&self) -> Option<u64> {
        let here = self.scrolls.iter().filter(|(_, s)| s.used + 2 > self.frame && s.area.has(self.mouse));
        let (key, s) = here.max_by_key(|(_, s)| (s.used, s.order))?;
        (!self.covered(s.hits)).then_some(*key)
    }

    /// Un panel dibujado después de los primeros `from` botones tapa lo que hay bajo el mouse.
    fn covered(&self, from: usize) -> bool {
        self.hits.iter().skip(from).any(|h| h.area.has(self.mouse) && self.panel(h))
    }

    fn panel(&self, h: &Hit<A>) -> bool {
        h.act.is_none() && h.slide.is_none() || h.area.w * h.area.h > self.w * self.h * 0.95
    }

    /// El botón que recibiría un clic ahora.
    pub fn under(&self) -> u64 {
        self.top().map_or(0, |h| h.id)
    }

    // ---------- Explicaciones ----------

    /// El botón `id` no tiene texto: al rato de estar encima se explica.
    pub fn named(&mut self, id: u64) {
        self.named.push(id);
    }

    /// Botón sin texto sobre el que el mouse lleva un rato: dónde está y qué hace.
    pub fn puzzled(&mut self) -> Option<(Rect, A)> {
        let busy = self.down || self.dragging || self.slide.is_some() || self.roam.is_some();
        let top = self.top().filter(|h| !busy && h.id != 0 && self.named.contains(&h.id));
        let Some((key, area, act)) = top.and_then(|h| Some((h.id, h.area, h.act.clone()?))) else {
            self.quiet(0);
            self.hushed &= self.down;
            return None;
        };
        if key != self.rest.0 {
            self.quiet(key);
        }
        if self.hushed {
            self.telling = false;
            return None;
        }
        // Recién se leyó otra: la siguiente no se hace esperar.
        let soon = self.told.is_some_and(|t| t.elapsed().as_secs_f32() < 0.5);
        self.telling |= soon || self.rest.1.elapsed().as_secs_f32() >= PATIENCE;
        self.idle |= !self.telling;
        self.telling.then_some((area, act))
    }

    fn quiet(&mut self, key: u64) {
        if std::mem::take(&mut self.telling) {
            self.told = Some(Instant::now());
        }
        self.rest = (key, Instant::now());
    }

    /// El campo de texto que está bajo el mouse.
    pub fn field_here(&self) -> Option<&A> {
        self.top().filter(|h| h.text)?.act.as_ref()
    }

    pub fn wheel(&mut self, by: f32) -> bool {
        let Some(s) = self.scroll_here().and_then(|key| self.scrolls.get_mut(&key)) else { return false };
        s.goal = (s.goal + by).clamp(0., s.most);
        s.handled = Some(Instant::now());
        true
    }

    pub fn to_top(&mut self, id: u64) {
        if let Some(s) = self.scrolls.get_mut(&id) {
            s.goal = 0.;
        }
    }

    /// Lleva una lista de a poco hasta ahí.
    pub fn scroll_to(&mut self, id: u64, goal: f32) {
        if let Some(s) = self.scrolls.get_mut(&id) {
            let goal = goal.clamp(0., s.most);
            self.moving |= s.goal != goal;
            s.goal = goal;
        }
    }

    /// La movió una persona hace menos de `time`.
    pub fn handled(&self, id: u64, time: Duration) -> bool {
        self.scrolls.get(&id).and_then(|s| s.handled).is_some_and(|at| at.elapsed() < time)
    }

    /// La lista vuelve al comienzo de una vez, sin pasar por todo lo del medio.
    pub fn at_top(&mut self, id: u64) {
        if let Some(s) = self.scrolls.get_mut(&id) {
            (s.at, s.goal) = (0., 0.);
        }
    }

    /// Hay una lista bajo el mouse que todavía puede subir.
    pub fn can_rise(&self) -> bool {
        self.scroll_here().is_some_and(|key| self.scrolls[&key].goal > 0.)
    }

    /// Mueve una lista arrastrando su barra. `y` va de 0 a 1.
    pub fn drag_scroll(&mut self, id: u64, y: f32) {
        if let Some(s) = self.scrolls.get_mut(&id) {
            s.goal = (y * (s.most + s.area.h) - s.area.h / 2.).clamp(0., s.most);
            s.at = s.goal;
            s.moved = 1.;
            s.handled = Some(Instant::now());
        }
    }

    // ---------- Animación ----------

    /// Acerca un valor a `goal`. `speed` alto es más rápido; arranca en `from`.
    pub fn ease_from(&mut self, id: u64, from: f32, goal: f32, speed: f32) -> f32 {
        let a = self.anims.entry(id).or_insert((from, 0));
        a.1 = self.frame;
        let gap = goal - a.0;
        a.0 = if self.still || gap.abs() < 0.002 * (1. + goal.abs()) { goal } else { a.0 + gap * (1. - (-speed * self.dt).exp()) };
        self.moving |= a.0 != goal;
        a.0
    }

    /// Valor actual de una animación, sin moverla.
    pub fn peek(&self, id: u64) -> f32 {
        self.anims.get(&id).map_or(0., |a| a.0)
    }

    pub fn ease(&mut self, id: u64, goal: f32, speed: f32) -> f32 {
        self.ease_from(id, goal, goal, speed)
    }

    /// Va hasta `goal` a paso parejo y tarda `length` segundos de 0 a 1. Para darle una curva.
    pub fn glide(&mut self, id: u64, goal: f32, length: f32) -> f32 {
        let step = self.dt / length;
        let a = self.anims.entry(id).or_insert((goal, 0));
        a.1 = self.frame;
        a.0 = if self.still || (goal - a.0).abs() <= step { goal } else { a.0 + step.copysign(goal - a.0) };
        self.moving |= a.0 != goal;
        a.0
    }

    /// Como `ease`, pero si quedó lejos arranca desde cerca: no cruza toda la pantalla.
    pub fn ease_near(&mut self, id: u64, goal: f32, speed: f32, most: f32) -> f32 {
        if let Some(a) = self.anims.get_mut(&id) {
            a.0 = a.0.clamp(goal - most, goal + most);
        }
        self.ease(id, goal, speed)
    }

    /// Avance de 0 a 1 de algo que empezó en `since`.
    pub fn since(&mut self, since: Instant, delay: f32, length: f32) -> f32 {
        if self.still {
            return 1.;
        }
        let t = ((since.elapsed().as_secs_f32() - delay) / length).clamp(0., 1.);
        self.moving |= t < 1.;
        t
    }

    /// Se acaba de sacar algo de la pantalla.
    pub fn settle(&mut self, since: Option<Instant>) {
        if since != self.settling.map(|s| s.0) {
            self.settling = since.map(|s| (s, self.frame));
        }
        if self.slots.len() > 600 {
            let frame = self.frame;
            self.slots.retain(|_, s| s.1 + 600 > frame);
        }
    }

    /// Lugar de algo que puede correrse: va del anterior al nuevo. Lo recién llegado
    /// aparece de a poco, y eso es lo segundo que devuelve.
    pub fn slot(&mut self, key: u64, r: Rect) -> (Rect, f32) {
        if let Some((since, start)) = self.settling {
            let t = self.since(since, 0., 0.55);
            if t < 1. {
                let t = curve([0.3, 0., 0.1, 1.], t);
                let mid = |a: f32, b: f32| a + (b - a) * t;
                return match self.slots.get(&key) {
                    Some((old, seen)) if seen + 1 >= start => {
                        (rect(mid(old.x, r.x), mid(old.y, r.y), mid(old.w, r.w), mid(old.h, r.h)), 1.)
                    }
                    _ => (r, t),
                };
            }
        }
        self.slots.insert(key, (r, self.frame));
        (r, 1.)
    }

    // ---------- Grupos ----------

    pub fn clipped(&mut self, area: Rect, radius: f32, f: impl FnOnce(&mut Self)) {
        let old = *self.clips.last().unwrap();
        let moved = self.map(area);
        let inner = moved.cut(&old.area);
        // Un recorte recto dentro de otro redondeado conserva el redondeado si no lo achica.
        let same = |a: Rect, b: Rect| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 0.1;
        let clip = if radius <= 0. && same(inner, old.area) {
            old
        } else {
            Clip { area: inner, radius: if radius > 0. && same(inner, moved) { radius * self.zoom.0 } else { -1. } }
        };
        self.clips.push(clip);
        f(self);
        self.clips.pop();
    }

    /// Todo lo que dibuje `f` sale más transparente, corrido y agrandado desde `around`.
    pub fn group(&mut self, alpha: f32, shift: (f32, f32), zoom: f32, around: (f32, f32), f: impl FnOnce(&mut Self)) {
        let (old, a) = (self.zoom, self.alpha);
        let inner = (zoom, around.0 * (1. - zoom) + shift.0, around.1 * (1. - zoom) + shift.1);
        self.zoom = (old.0 * inner.0, old.0 * inner.1 + old.1, old.0 * inner.2 + old.2);
        self.alpha *= alpha;
        f(self);
        (self.zoom, self.alpha) = (old, a);
    }

    fn map(&self, r: Rect) -> Rect {
        let (k, x, y) = self.zoom;
        rect(r.x * k + x, r.y * k + y, r.w * k, r.h * k)
    }

    pub fn visible(&self, r: Rect) -> bool {
        let c = self.map(r).cut(&self.clips.last().unwrap().area);
        c.w > 0. && c.h > 0.
    }

    fn push(&mut self, r: Rect, mut q: Quad) {
        let r = self.map(r);
        let clip = *self.clips.last().unwrap();
        let grow = if q.p[2] == 5. { q.p[1] } else { 0. };
        let seen = rect(r.x - grow, r.y - grow, r.w + 2. * grow, r.h + 2. * grow).cut(&clip.area);
        if seen.w <= 0. || seen.h <= 0. || self.alpha <= 0.003 {
            return;
        }
        let (s, z) = (self.scale, self.zoom.0);
        q.rect = [r.x * s, r.y * s, r.w * s, r.h * s];
        let c = clip.area;
        q.clip = [c.x * s, c.y * s, c.right() * s, c.bottom() * s];
        // Un recorte recto cae siempre en píxeles enteros.
        q.g[0] = if clip.radius > 0. { clip.radius * s } else { 0.01 };
        if clip.radius <= 0. {
            q.clip = q.clip.map(f32::round);
        }
        if matches!(q.p[2] as i32, 2..=4) && q.p[1] > 0. {
            let whole = self.map(rect(q.c2[0], q.c2[1], q.c2[2], q.c2[3]));
            q.c2 = [whole.x * s, whole.y * s, whole.w * s, whole.h * s];
        }
        q.p[0] *= s * z;
        q.p[1] *= s * z;
        if q.h[0] > 0. {
            let o = if q.h[0] < 1.5 { self.zoom.2 } else { self.zoom.1 };
            q.h[1] = (q.h[1] * z + o) * s;
            q.h[2] = (q.h[2] * z + o) * s;
        }
        q.c1[3] *= self.alpha;
        if q.p[2] >= 9. {
            q.c2[3] *= self.alpha;
            if q.p[2] == 10. {
                q.c1[3] /= self.alpha.max(0.01);
                q.g[1] = self.alpha;
            }
        } else if q.p[2] != 8. && !(matches!(q.p[2] as i32, 2..=4) && q.p[1] > 0.) {
            q.c2[3] *= self.alpha;
        }
        self.quads.push(q);
    }

    // ---------- Formas ----------

    pub fn fill(&mut self, r: Rect, radius: f32, c: Color) {
        self.push(r, Quad { c1: c, c2: c, p: [radius, 0., 0., 0.], ..Quad::default() });
    }

    /// Alineado a píxeles enteros, para líneas finas.
    pub fn line(&mut self, r: Rect, c: Color) {
        let s = self.scale;
        let snap = |v: f32| (v * s).round() / s;
        self.fill(rect(snap(r.x), snap(r.y), snap(r.w).max(1. / s), snap(r.h).max(1. / s)), 0., c);
    }

    pub fn stroke(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        self.push(r, Quad { c1: c, c2: c, p: [radius, width, 0., 0.], ..Quad::default() });
    }

    /// Degradado de `a` a `b`, hacia abajo o hacia la derecha.
    pub fn shade(&mut self, r: Rect, a: Color, b: Color, across: bool) {
        self.push(r, Quad { c1: a, c2: b, g: [0., 0., if across { 2. } else { 1. }, 0.], ..Quad::default() });
    }

    /// Como `shade`, de arriba a abajo y con esquinas redondas.
    pub fn veil(&mut self, r: Rect, radius: f32, a: Color, b: Color) {
        self.push(r, Quad { c1: a, c2: b, p: [radius, 0., 0., 0.], g: [0., 0., 1., 0.], ..Quad::default() });
    }

    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, down: f32, c: Color) {
        let r = rect(r.x, r.y + down, r.w, r.h);
        self.push(r, Quad { c1: c, c2: c, p: [radius, blur, 5., 0.], ..Quad::default() });
    }

    pub fn glow(&mut self, r: Rect, c: Color) {
        self.push(r, Quad { c1: c, c2: c, p: [0., 0., 6., 0.], ..Quad::default() });
    }

    /// Botón redondo que tiembla como una gota al tocarlo y se estira hacia el mouse.
    pub fn liquid(&mut self, id: u64, r: Rect, hot: bool, c: Color) {
        let on = self.ease(id ^ 0x11, f32::from(u8::from(hot)), 12.);
        let (cx, cy) = r.center();
        let at = ((self.mouse.0 - cx) / r.w * 2., (self.mouse.1 - cy) / r.h * 2.);
        let x = self.ease(id ^ 0x12, if hot { at.0.clamp(-1., 1.) } else { 0. }, 14.);
        let y = self.ease(id ^ 0x13, if hot { at.1.clamp(-1., 1.) } else { 0. }, 14.);
        let since = self.jolts.get(&id).map(|s| s.elapsed().as_secs_f32()).filter(|_| !self.still);
        let (swing, phase) = match since {
            Some(t) if t < JOLT => {
                self.moving = true;
                (0.13 * (-3.4 * t).exp() * (1. - t / JOLT), t * 15.)
            }
            _ => (0., 0.),
        };
        let pull = 0.15 * on;
        let q = Quad {
            c1: c,
            c2: [swing, phase, 0., 0.],
            p: [r.w / 2., 0., 11., 0.],
            // `h` empieza en cero: acá no es un desvanecido, sino hacia dónde se estira.
            h: [0., x * pull, y * pull, 0.],
            ..Quad::default()
        };
        self.push(r.scaled(1.4), q);
    }

    /// Ícono lleno hasta `level`, con la superficie ondulando.
    pub fn filled(&mut self, path: &'static str, x: f32, y: f32, size: f32, level: f32, c: Color) {
        let before = self.quads.len();
        self.icon(path, x, y, size, 0., c);
        if self.quads.len() > before && level < 1. {
            let phase = self.time * 11.;
            let q = self.quads.last_mut().unwrap();
            q.g[2] = 4.;
            q.c2 = [level * 1.12, phase, 0.07 * (1. - level) + 0.02, 1.];
        }
    }

    /// Color de un vidrio según la transparencia elegida.
    fn tint(&self, c: Color) -> Color {
        let k = self.clear.clamp(0., 1.);
        // Los botones son un velo claro: hacerlos opacos los volvería blancos.
        let veil = c[..3] == self.theme.s2[..3] && c[3] == self.theme.s2[3];
        let a = if k >= 0.5 {
            c[3] * (1. - (k * 2. - 1.) * 0.85)
        } else if veil {
            c[3]
        } else {
            mix(c[3], 0.97, 1. - k * 2.)
        };
        [c[0], c[1], c[2], a]
    }

    /// Superficie apoyada sobre el fondo: tarjeta, campo o panel.
    pub fn card(&mut self, r: Rect, radius: f32, c: Color) {
        if self.theme.glass {
            let light = if self.inside { 1. } else { 0. };
            let c = self.tint(c);
            self.push(r, Quad { c1: c, c2: self.theme.rim, p: [radius, 0., 9., 0.], g: [0., 0., 0., light], ..Quad::default() });
        } else {
            self.fill(r, radius, c);
            self.stroke(r, radius, 1., self.theme.ln);
        }
    }

    /// Superficie que flota sobre lo demás. En los temas de vidrio se ve lo de atrás.
    pub fn float(&mut self, r: Rect, radius: f32, c: Color) {
        self.shadow(r, radius, 40., 18., fade(self.theme.sh, if self.theme.light { 0.7 } else { 0.8 }));
        if self.theme.glass {
            // `cuts` pide difuminar lo dibujado hasta acá.
            self.cuts.push(self.quads.len());
            let c = self.tint(c);
            self.push(r, Quad { c1: c, c2: self.theme.rim, p: [radius, 0., 10., 0.], g: [0., 0., 0., 1.], ..Quad::default() });
        } else {
            self.fill(r, radius, c);
            self.stroke(r, radius, 1., self.theme.rim);
        }
    }

    pub fn glass_only(&mut self, r: Rect, c: Color) {
        self.cuts.push(self.quads.len());
        let c = self.tint(c);
        self.push(r, Quad { c1: c, c2: self.theme.rim, p: [0., 0., 10., 0.], g: [0., 0., 0., 0.], ..Quad::default() });
    }

    /// Fondo de los temas de vidrio.
    pub fn wall(&mut self) {
        let Some((_, layer, since, _)) = self.covers.wall.clone() else {
            return;
        };
        let t = self.since(since, 0., 1.);
        let all = rect(0., 0., self.w, self.h);
        // La portada es cuadrada: se muestra la franja del medio.
        let crop = (1. - (self.h / self.w).min(1.)) / 2.;
        for (layer, a) in [(1 - layer, 1.), (layer, t)] {
            if a > 0. && (layer != 1 - layer || t < 1.) {
                let c = [1., 1., 1., a];
                self.push(all, Quad { uv: [0.08, crop, 0.92, 1. - crop], c1: c, c2: c, p: [0., 0., 7., layer as f32], ..Quad::default() });
            }
        }
    }

    /// Lo anterior al cambio de tema, fuera del círculo.
    pub fn old_theme(&mut self, center: (f32, f32), radius: f32) {
        let s = self.scale;
        let q = Quad { c1: [1.; 4], c2: [center.0 * s, center.1 * s, radius * s, 0.], p: [0., 0., 8., 0.], ..Quad::default() };
        self.push(rect(0., 0., self.w, self.h), q);
    }

    // ---------- Portadas ----------

    pub fn cover(&mut self, r: Rect, radius: f32, url: &str, tier: usize) {
        self.picture(r, radius, url, tier, 1., [0.; 4]);
    }

    /// `ramp`: eje (1 vertical, 2 horizontal), desde dónde es transparente, hasta dónde
    /// llega a verse entera, y cuánto se ve como mínimo.
    pub fn picture(&mut self, r: Rect, radius: f32, url: &str, tier: usize, light: f32, ramp: [f32; 4]) {
        if !self.visible(r) {
            return;
        }
        let found = self.covers.find(url, tier, self.frame);
        let seen = found.map_or(0., |f| (f.1 / 0.35).min(1.));
        if seen < 1. {
            // Mientras llega la grande se usa cualquier otra que ya esté.
            let spare = (0..3).filter(|t| *t != tier).find_map(|t| {
                let i = self.covers.slots[t].iter().position(|s| s.url == url && s.ready.is_some())?;
                Some((t, i as u32))
            });
            match spare {
                Some((t, layer)) => self.image(r, radius, t, layer, light, 1., ramp),
                None => {
                    let c = if self.theme.glass { self.theme.ov } else { self.theme.s2 };
                    self.push(r, Quad { c1: c, c2: c, p: [radius, 0., 0., 0.], h: ramp, ..Quad::default() });
                    if url.is_empty() {
                        let size = (r.w.min(r.h) * 0.42).min(90.);
                        let (cx, cy) = r.center();
                        self.icon(NOTE, cx, cy, size, 1.6, fade(self.theme.mu, 0.6));
                    }
                }
            }
        }
        if let Some((layer, _)) = found {
            self.image(r, radius, tier, layer, light, seen, ramp);
            self.moving |= seen < 1.;
        }
    }

    /// Una portada cortada en tiras. `shift` dice cuánto se corre cada una, en partes del alto.
    pub fn strips(&mut self, r: Rect, radius: f32, url: &str, light: f32, shift: &[f32]) {
        if !self.visible(r) {
            return;
        }
        let Some((layer, age)) = self.covers.find(url, 1, self.frame) else { return };
        let seen = (age / 0.35).min(1.);
        self.moving |= seen < 1.;
        // Lo que se ve de la portada sin correr. Sobra arriba y abajo para poder moverla.
        let most = shift.iter().fold(0f32, |m, s| m.max(s.abs()));
        let tall = (r.h / r.w).min(1. - 2. * most * r.h / r.w);
        let wide = r.w / shift.len() as f32;
        for (i, by) in shift.iter().enumerate() {
            let from = i as f32 / shift.len() as f32;
            // Un poco más anchas, para que entre dos no se vea el fondo.
            let more = if i + 1 < shift.len() { 1. } else { 0. };
            let part = rect(r.x + from * r.w, r.y, wide + more, r.h);
            let v = (1. - tall) / 2. - by * tall;
            self.push(part, Quad {
                uv: [from, v, from + part.w / r.w, v + tall],
                c1: [1., 1., 1., seen],
                c2: [r.x, r.y, r.w, r.h],
                p: [radius, 1., 3., layer as f32],
                g: [0., light, 0., 0.],
                ..Quad::default()
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn image(&mut self, r: Rect, radius: f32, tier: usize, layer: u32, light: f32, alpha: f32, ramp: [f32; 4]) {
        // Rellena el rectángulo sin deformar: recorta lo que sobra.
        let (u, v) = if r.w < r.h { ((1. - r.w / r.h) / 2., 0.) } else { (0., (1. - r.h / r.w) / 2.) };
        let z = |v: f32| 0.5 - (0.5 - v) / self.crop;
        let (u, v) = (z(u), z(v));
        let c = [1., 1., 1., alpha];
        self.push(r, Quad {
            uv: [u, v, 1. - u, 1. - v],
            c1: c,
            c2: c,
            p: [radius, 0., 2. + tier as f32, layer as f32],
            g: [0., light, 0., 0.],
            h: ramp,
            ..Quad::default()
        });
    }

    // ---------- Texto ----------

    fn sprite(&mut self, x: f32, y: f32, run: Run, zoom: f32, c: Color) {
        let k = 1. / ATLAS as f32;
        let (u, v) = (run.at.0 as f32 * k, run.at.1 as f32 * k);
        let (w, h) = (run.size.0 as f32, run.size.1 as f32);
        let uv = [u, v, u + w * k, v + h * k];
        let s = self.scale;
        self.push(rect(x, y, w / s * zoom, h / s * zoom), Quad { uv, c1: c, c2: c, p: [0., 0., 1., 0.], ..Quad::default() });
    }

    /// `y` es el centro del renglón. Devuelve el ancho.
    #[allow(clippy::too_many_arguments)]
    pub fn label(&mut self, x: f32, y: f32, text: &str, style: Style, c: Color, max: f32, align: Align) -> f32 {
        if text.is_empty() || max <= 2. {
            return 0.;
        }
        let s = self.scale;
        let real = Style { size: style.size * s, ..style };
        let run = self.text.run(text, real, max * s, &mut self.uploads);
        let w = run.width / s;
        let x = match align {
            Align::Left => x,
            Align::Center => x - w / 2.,
            Align::Right => x - w,
        };
        // La mitad de una minúscula queda algo más abajo que la mitad del renglón.
        let up = real.size * 0.035;
        let (mut px, mut py) = (x * s - 2., y * s - up - run.size.1 as f32 / 2.);
        // Quieto cae en píxeles enteros y se ve nítido.
        if self.zoom.0 == 1. {
            px = (px + self.zoom.1 * s).round() - self.zoom.1 * s;
            py = (py + self.zoom.2 * s).round() - self.zoom.2 * s;
        }
        self.sprite(px / s, py / s, run, 1., c);
        w
    }

    pub fn write(&mut self, x: f32, y: f32, text: &str, style: Style, c: Color, max: f32) -> f32 {
        self.label(x, y, text, style, c, max, Align::Left)
    }

    pub fn measure(&mut self, text: &str, style: Style) -> f32 {
        let s = self.scale;
        self.text.width(text, Style { size: style.size * s, ..style }) / s
    }

    /// Reparte en renglones por palabras. El último puede quedar más largo que `max`.
    pub fn wrap(&mut self, text: &str, style: Style, max: f32, most: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            let joined = lines.last().map(|l| format!("{l} {word}"));
            match joined {
                Some(j) if lines.len() == most || self.measure(&j, style) <= max => *lines.last_mut().unwrap() = j,
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    }

    /// Ícono centrado en (`x`, `y`). `line` cero lo rellena.
    pub fn icon(&mut self, path: &'static str, x: f32, y: f32, size: f32, line: f32, c: Color) {
        let s = self.scale;
        let px = (size * s).round().max(1.) as u32;
        let run = self.text.icon(path, px, line, &mut self.uploads);
        let half = px as f32 / s / 2.;
        let (mut left, mut top) = (x - half, y - half);
        if self.zoom.0 == 1. {
            left = ((left + self.zoom.1) * s).round() / s - self.zoom.1;
            top = ((top + self.zoom.2) * s).round() / s - self.zoom.2;
        }
        self.sprite(left, top, run, 1., c);
    }

    /// El logo de Fluify, centrado en (`x`, `y`).
    pub fn logo(&mut self, x: f32, y: f32, size: f32) {
        let s = self.scale;
        let px = (size * s).round().max(1.) as u32;
        let run = self.text.icon(crate::text::LOGO, px, 0., &mut self.uploads);
        let half = px as f32 / s / 2.;
        self.sprite(x - half, y - half, run, 1., rgb(0x8ff7bd));
        // Degradado en diagonal, de claro a oscuro.
        if let Some(q) = self.quads.last_mut().filter(|q| q.p[2] == 1.) {
            let alpha = q.c1[3];
            q.c2 = fade(rgb(0x22c48a), alpha);
            q.g[2] = 3.;
        }
        crate::fiestas::hats(self, x, y, size);
    }

    // ---------- Zonas sensibles ----------

    fn add(&mut self, r: Rect, id: u64, act: Option<A>, slide: Option<Slide>, text: bool) {
        let area = self.map(r).cut(&self.clips.last().unwrap().area);
        if area.w > 0. && area.h > 0. {
            self.hits.push(Hit { area, id, act, slide, text });
        }
    }

    /// Zona que responde al mouse. Devuelve si está encima.
    pub fn hit(&mut self, id: u64, r: Rect, act: A) -> bool {
        self.add(r, id, Some(act), None, false);
        self.hot == id
    }

    /// El botón `id` también se puede arrastrar.
    pub fn grip(&mut self, id: u64, act: A) {
        self.grips.push((id, act));
    }

    /// Lugar donde se puede soltar lo que se arrastra. Devuelve si está encima.
    pub fn target(&mut self, r: Rect, act: A) -> bool {
        let area = self.map(r).cut(&self.clips.last().unwrap().area);
        // Lo que se dibujó después tapa a lo anterior.
        self.targets.push((area, act));
        // Puede haber otro encima, como un panel: manda el que quedó arriba en el cuadro anterior.
        self.dragging && self.landing == Some(self.targets.len() - 1)
    }

    /// Lo que hace el clic derecho en `r`.
    pub fn context(&mut self, r: Rect, act: A) {
        let area = self.map(r).cut(&self.clips.last().unwrap().area);
        self.menus.push((area, act, self.hits.len()));
    }

    /// El clic derecho donde está el mouse, si no lo tapa un panel.
    pub fn secondary(&self) -> Option<A> {
        let (_, act, from) = self.menus.iter().rev().find(|m| self.inside && m.0.has(self.mouse))?;
        (!self.covered(*from)).then(|| act.clone())
    }

    /// Tapa lo que hay debajo sin hacer nada.
    pub fn block(&mut self, r: Rect) {
        self.add(r, 0, None, None, false);
    }

    pub fn field(&mut self, id: u64, r: Rect, act: A) {
        self.add(r, id, Some(act), None, true);
    }

    pub fn slider(&mut self, id: u64, r: Rect, slide: Slide) -> bool {
        self.add(r, id, None, Some(slide), false);
        self.hot == id
    }

    /// Se está moviendo esa barra, aunque el mouse se haya ido de encima.
    pub fn sliding(&self, id: u64) -> bool {
        self.slide.is_some() && self.pressed == id
    }

    /// Está encima de `r`, sin un panel que lo tape.
    pub fn over(&self, r: Rect) -> bool {
        self.within(r) && self.roam.is_none() && !self.panels.iter().any(|i| *i > self.hits.len())
    }

    /// Está encima de `r`, aunque haya algo adelante.
    pub fn within(&self, r: Rect) -> bool {
        self.inside && !self.dragging && self.map(r).cut(&self.clips.last().unwrap().area).has(self.mouse)
    }

    pub fn is_pressed(&self, id: u64) -> bool {
        self.down && self.pressed == id
    }

    // ---------- Listas largas ----------

    /// Llama a `f` con el corrimiento. `f` devuelve el alto total del contenido.
    pub fn scroll(&mut self, id: u64, area: Rect, f: impl FnOnce(&mut Self, f32) -> f32) {
        let mut s = self.scrolls.get(&id).copied().unwrap_or_default();
        (s.used, s.area, s.order) = (self.frame, self.map(area), self.hits.len());
        // Dos listas sin botones entre medio: la de adentro va después.
        s.order = s.order * 8 + self.clips.len().min(7);
        let mut total = 0.;
        self.clipped(area, 0., |ui| total = f(ui, s.at));
        s.most = (total - area.h).max(0.);
        s.hits = self.hits.len();
        if s.goal > s.most {
            s.goal = s.most;
            s.at = s.at.min(s.most);
        }
        self.scrolls.insert(id, s);
        if s.most > 1. {
            let long = (area.h * area.h / total).max(36.);
            let top = area.y + (area.h - long) * s.at / s.most;
            let bar = rect(area.right() - 8., area.y, 8., area.h);
            let hot = self.slider(id ^ 0x5c20, bar, Slide::Scroll(id));
            let a = self.ease(id ^ 0x5c21, if hot { 1. } else { s.moved.min(1.) * 0.7 }, 12.);
            if a > 0.01 {
                self.fill(rect(area.right() - 7., top + 3., 4., long - 6.), 2., fade(self.theme.mu, a * 0.8));
            }
        }
    }

    /// Alto de lo que tenía la lista en el cuadro anterior.
    pub fn tall(&self, id: u64) -> f32 {
        self.scrolls.get(&id).map_or(0., |s| if s.most > 0. { s.most + s.area.h } else { 0. })
    }

    /// Cuánto se bajó en esta lista. `None` si entra entera.
    pub fn went_down(&self, id: u64) -> Option<f32> {
        self.scrolls.get(&id).filter(|s| s.most > 0.).map(|s| s.goal)
    }

    /// Falta poco para llegar al final de la lista.
    pub fn near_end(&self, id: u64) -> bool {
        self.scrolls.get(&id).is_none_or(|s| s.goal + s.area.h * 1.5 > s.most)
    }
}

pub const NOTE: &str = "M9 18V6l10-2v12M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 16a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z";
