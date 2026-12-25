//! Carátulas: se bajan una vez, quedan en disco y se entregan del tamaño pedido.

use image::imageops::FilterType;
use image::RgbImage;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::SystemTime;

/// Comienzo de una imagen armada con cuatro portadas, separadas por barras.
pub const QUILT: &str = "cuatro:";

/// Tope de la carpeta de carátulas, que se recorta al abrir la app.
const DISK_LIMIT: u64 = 80 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Request {
    pub url: String,
    pub size: u32,
    /// Es para el fondo: sale difuminada y con su color dominante.
    pub tint: bool,
}

pub struct Loaded {
    pub request: Request,
    /// RGBA de `size` × `size`, seguido de sus dos mitades. Con `tint`, solo uno y difuminado.
    pub pixels: Option<Vec<u8>>,
    pub tint: Option<Tint>,
}

/// Matiz (0 a 360) y saturación (0 a 1) que dominan en una carátula.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub hue: f32,
    pub saturation: f32,
}

#[derive(Default)]
struct Queue {
    waiting: Vec<Request>,
    /// Pedidas y aún sin entregar, para no pedirlas dos veces.
    known: HashSet<Request>,
}

pub struct Loader {
    shared: Arc<(Mutex<Queue>, Condvar)>,
}

impl Loader {
    /// Tres hilos: bajar de a una se nota al recorrer una lista.
    pub fn new(folder: PathBuf, deliver: impl Fn(Loaded) + Send + Sync + 'static) -> Self {
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let deliver = Arc::new(deliver);
        let _ = fs::create_dir_all(&folder);
        for n in 0..3 {
            let (shared, deliver, folder) = (shared.clone(), deliver.clone(), folder.clone());
            std::thread::spawn(move || {
                if n == 0 {
                    prune(&folder, DISK_LIMIT);
                }
                work(&shared, &folder, &*deliver);
            });
        }
        Self { shared }
    }

    /// Sin hilos ni carpeta, para una ventana que no muestra portadas.
    #[cfg(windows)]
    pub fn idle() -> Self {
        Self { shared: Arc::default() }
    }

    /// `backlog` limita las pendientes: al desplazarse rápido se olvidan las antiguas.
    pub fn request(&self, request: Request, backlog: usize) {
        let (lock, ready) = &*self.shared;
        let mut queue = lock.lock().unwrap();
        if !queue.known.insert(request.clone()) {
            return;
        }
        queue.waiting.push(request);
        if queue.waiting.len() > backlog
            && let Some(i) = queue.waiting.iter().position(|r| !r.tint)
        {
            let dropped = queue.waiting.remove(i);
            queue.known.remove(&dropped);
        }
        ready.notify_one();
    }
}

fn work(shared: &(Mutex<Queue>, Condvar), folder: &Path, deliver: &dyn Fn(Loaded)) {
    let (lock, ready) = shared;
    loop {
        let request = {
            let mut queue = lock.lock().unwrap();
            loop {
                // Primero lo último pedido: es lo que se está viendo ahora.
                match queue.waiting.pop() {
                    Some(request) => break request,
                    None => queue = ready.wait(queue).unwrap(),
                }
            }
        };
        let full = load(folder, &request.url, request.size);
        let tint = full.as_ref().filter(|_| request.tint).map(dominant);
        let pixels = full.map(|f| {
            let first = fill(&f, request.size);
            if request.tint {
                return to_rgba(&image::imageops::blur(&first, 3.2));
            }
            // La imagen y sus dos mitades, para que las listas no se vean dentadas.
            let half = fill(&first, request.size / 2);
            let quarter = fill(&half, request.size / 4);
            [to_rgba(&first), to_rgba(&half), to_rgba(&quarter)].concat()
        });
        lock.lock().unwrap().known.remove(&request);
        deliver(Loaded {
            request,
            pixels,
            tint,
        });
    }
}

/// Guarda una imagen propia como si ya se hubiera bajado, y devuelve cómo pedirla.
pub fn keep(bytes: &[u8]) -> Option<String> {
    let folder = folder();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let url = format!("propia:{hash:016x}");
    fs::create_dir_all(&folder).ok()?;
    fs::write(folder.join(name(&url)), bytes).ok()?;
    Some(url)
}

pub fn folder() -> PathBuf {
    crate::store::bulky_dir().join("caratulas")
}

pub fn name(url: &str) -> String {
    // FNV-1a: solo hace falta un nombre de archivo estable.
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Spotify guarda cada tapa en varios tamaños, que se distinguen por el comienzo del id.
fn sharper(url: &str) -> Option<String> {
    let better = url.replace("/ab67616d00001e02", "/ab67616d0000b273");
    (better != url).then_some(better)
}

fn load(folder: &Path, url: &str, size: u32) -> Option<RgbImage> {
    if size > 400
        && let Some(better) = sharper(url)
        && let Some(image) = fetch(folder, &better)
    {
        return Some(image);
    }
    fetch(folder, url)
}

fn fetch(folder: &Path, url: &str) -> Option<RgbImage> {
    if let Some(parts) = url.strip_prefix(QUILT) {
        let mut all = RgbImage::new(600, 600);
        for (i, part) in parts.split('|').take(4).enumerate() {
            let piece = fill(&fetch(folder, part)?, 300);
            image::imageops::replace(&mut all, &piece, (i as i64 % 2) * 300, (i as i64 / 2) * 300);
        }
        return Some(all);
    }
    if let Some(path) = crate::musica::cover_file(url) {
        return decode(&fs::read(path).ok()?);
    }
    let path = folder.join(name(url));
    if let Ok(bytes) = fs::read(&path)
        && let Some(image) = decode(&bytes)
    {
        return Some(image);
    }
    let bytes = crate::api::download(url)?;
    let image = decode(&bytes)?;
    // Si no se puede guardar, la próxima vez se vuelve a bajar y ya está.
    let _ = fs::write(&path, &bytes);
    Some(image)
}

fn decode(bytes: &[u8]) -> Option<RgbImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgb8())
}

/// Borra las más antiguas hasta que la carpeta quepa en el tope.
fn prune(folder: &Path, limit: u64) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, size, path) in files {
        if total <= limit {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// Recorta un cuadrado del centro y lo lleva al tamaño pedido.
fn fill(full: &RgbImage, size: u32) -> RgbImage {
    let (w, h) = full.dimensions();
    let side = w.min(h).max(1);
    let view = image::imageops::crop_imm(full, (w - side) / 2, (h - side) / 2, side, side);
    image::imageops::resize(&*view, size, size, FilterType::Triangle)
}

fn to_rgba(rgb: &RgbImage) -> Vec<u8> {
    rgb.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2], 255]).collect()
}

/// Reparte los píxeles en 24 matices y se queda con el que más pesa. Los grises casi
/// no cuentan, y una carátula en blanco y negro da saturación cero.
fn dominant(full: &RgbImage) -> Tint {
    let small = image::imageops::thumbnail(full, 48, 48);
    let mut buckets = [(0.0f32, 0.0f32, 0.0f32); 24];
    for p in small.pixels() {
        let [r, g, b] = p.0.map(|c| f32::from(c) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = max - min;
        if chroma < 0.08 {
            continue;
        }
        let hue = 60.0
            * if max == r {
                ((g - b) / chroma).rem_euclid(6.0)
            } else if max == g {
                (b - r) / chroma + 2.0
            } else {
                (r - g) / chroma + 4.0
            };
        let slot = &mut buckets[(hue / 15.0) as usize % 24];
        slot.0 += chroma;
        slot.1 += hue * chroma;
        slot.2 += chroma * chroma;
    }
    let best = buckets.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    // Menos del 2 % de color es ruido de la compresión, no un color de la tapa.
    if best.0 < 48.0 * 48.0 * 0.02 {
        return Tint {
            hue: 210.0,
            saturation: 0.0,
        };
    }
    Tint {
        hue: best.1 / best.0,
        saturation: (best.2 / best.0).clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encuentra_el_color_y_reconoce_el_blanco_y_negro() {
        let red = RgbImage::from_fn(60, 60, |x, _| {
            image::Rgb(if x < 20 { [200, 20, 20] } else { [30, 30, 30] })
        });
        let t = dominant(&red);
        assert!(!(15.0..345.0).contains(&t.hue) && t.saturation > 0.5);
        let grey = RgbImage::from_fn(60, 60, |x, _| image::Rgb([x as u8 * 4; 3]));
        assert_eq!(dominant(&grey).saturation, 0.0);
    }

    #[test]
    fn recorta_al_centro() {
        let wide = RgbImage::from_fn(300, 100, |x, _| {
            image::Rgb(if (100..200).contains(&x) { [0, 255, 0] } else { [255, 0, 0] })
        });
        let small = fill(&wide, 20);
        assert!(small.pixels().all(|p| p.0 == [0, 255, 0]));
        assert_eq!(to_rgba(&small).len(), 20 * 20 * 4);
    }

    #[test]
    fn la_carpeta_no_pasa_del_tope() {
        let dir = std::env::temp_dir().join(format!("fluify-poda-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for n in 0..5 {
            fs::write(dir.join(n.to_string()), [0u8; 10]).unwrap();
        }
        prune(&dir, 25);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
