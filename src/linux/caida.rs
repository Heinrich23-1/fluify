//! Si Fluify se cierra de golpe, deja escrito dónde fue. Queda solo en esta PC.

/// Pasado este tamaño se empieza de nuevo.
const MOST: u64 = 64 * 1024;

/// Desde acá, cualquier cierre inesperado queda anotado.
pub fn watch() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map_or_else(String::new, |l| format!("{}:{}", l.file(), l.line()));
        write(&format!("{place}\n  {}", info.payload_as_str().unwrap_or("sin mensaje")));
        usual(info);
    }));
    #[cfg(feature = "simulado")]
    if std::env::var("FINGIDO_CAE").as_deref() == Ok("panico") {
        panic!("caída de prueba");
    }
}

fn write(what: &str) {
    let t = crate::sys::local_time();
    let s = t.ms / 1000;
    let (version, hour, minute, second) = (env!("CARGO_PKG_VERSION"), s / 3600, s / 60 % 60, s % 60);
    let line = format!("{:04}-{:02}-{:02} {hour:02}:{minute:02}:{second:02}  Fluify {version}  {what}\n", t.year, t.month, t.day);
    let path = crate::store::data_dir().join("cierres.txt");
    let full = std::fs::metadata(&path).is_ok_and(|m| m.len() > MOST);
    let mut how = std::fs::OpenOptions::new();
    how.create(true).write(true).append(!full).truncate(full);
    let _ = std::fs::create_dir_all(crate::store::data_dir());
    // Si no se puede escribir, no hay nada más para hacer.
    if let Ok(mut out) = how.open(&path) {
        let _ = std::io::Write::write_all(&mut out, line.as_bytes());
    }
}
