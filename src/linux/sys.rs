//! Lo que Fluify le pide a Linux.

use super::LocalTime;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use zbus::zvariant::{OwnedValue, Value};

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").filter(|c| !c.is_empty()).map_or_else(|| home().join(".config"), PathBuf::from)
}

/// En Linux los datos quedan en un archivo que solo puede leer este usuario: ver `store::write`.
pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
    Some(plain.to_vec())
}

pub fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
    Some(sealed.to_vec())
}

// ---------- Archivos ----------

pub fn choose_image() -> Option<PathBuf> {
    let kinds = ["*.jpg", "*.jpeg", "*.png"];
    choose(crate::idioma::tr("Elige una imagen"), false, false, Some(("JPG, PNG", &kinds)), None)?.pop()
}

pub fn choose_music() -> Option<Vec<PathBuf>> {
    let kinds: Vec<String> = crate::archivos::KINDS.iter().map(|k| format!("*.{k}")).collect();
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    choose(crate::idioma::tr("Elige las canciones"), true, false, Some((crate::idioma::tr("Música"), &kinds)), None)
}

/// Pide una carpeta, empezando por la que contiene a `near`.
pub fn choose_folder(near: &Path, title: &str) -> Option<PathBuf> {
    let start = near.ancestors().skip(1).find(|p| p.is_dir());
    choose(title, false, true, None, start)?.pop()
}

/// Abre el selector de archivos del escritorio. Si no tiene, prueba con `zenity` o `kdialog`.
fn choose(title: &str, many: bool, folder: bool, kinds: Option<(&str, &[&str])>, start: Option<&Path>) -> Option<Vec<PathBuf>> {
    let found = ask_desktop(title, many, folder, kinds, start).or_else(|| ask_program(title, many, folder, kinds, start));
    if found.is_none() {
        crate::app::post(|app| app.say(crate::idioma::tr("No encontré con qué elegir archivos. Instala xdg-desktop-portal o zenity.")));
    }
    found.filter(|f| !f.is_empty())
}

/// Por el mismo camino que usan los navegadores. `None` si el escritorio no lo ofrece, y vacío si
/// se cerró sin elegir.
fn ask_desktop(title: &str, many: bool, folder: bool, kinds: Option<(&str, &[&str])>, start: Option<&Path>) -> Option<Vec<PathBuf>> {
    let bus = zbus::blocking::Connection::session().ok()?;
    let token = format!("fluify{}", std::process::id());
    let me = bus.unique_name()?.trim_start_matches(':').replace('.', "_");
    let request = format!("/org/freedesktop/portal/desktop/request/{me}/{token}");
    // Se escucha antes de preguntar: la respuesta puede llegar enseguida.
    let reply = zbus::blocking::Proxy::new(&bus, "org.freedesktop.portal.Desktop", request, "org.freedesktop.portal.Request").ok()?;
    let mut answers = reply.receive_signal("Response").ok()?;
    let portal = zbus::blocking::Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.FileChooser",
    )
    .ok()?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", token.as_str().into());
    options.insert("multiple", many.into());
    options.insert("directory", folder.into());
    if let Some((name, all)) = kinds {
        let all: Vec<(u32, &str)> = all.iter().map(|k| (0, *k)).collect();
        options.insert("filters", vec![(name, all)].into());
    }
    if let Some(start) = start {
        let mut path = start.as_os_str().as_bytes().to_vec();
        path.push(0);
        options.insert("current_folder", path.into());
    }
    portal.call_method("OpenFile", &("", title, options)).ok()?;
    let answer = answers.next()?;
    let (code, mut found): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize().ok()?;
    if code != 0 {
        return Some(Vec::new());
    }
    let links: Vec<String> = found.remove("uris")?.try_into().ok()?;
    Some(links.iter().filter_map(|l| local(l)).collect())
}

/// Con un programa aparte. `None` si no está ninguno de los dos.
fn ask_program(title: &str, many: bool, folder: bool, kinds: Option<(&str, &[&str])>, start: Option<&Path>) -> Option<Vec<PathBuf>> {
    let start = start.map(Path::to_owned).or_else(|| std::env::var_os("HOME").map(PathBuf::from)).unwrap_or_default();
    let mut zenity = Command::new("zenity");
    zenity.args(["--file-selection", "--separator=\n", "--title", title]).arg("--filename").arg(start.join(""));
    let mut kdialog = Command::new("kdialog");
    kdialog.args(["--title", title]);
    if many {
        zenity.arg("--multiple");
        kdialog.args(["--multiple", "--separate-output"]);
    }
    if folder {
        zenity.arg("--directory");
    }
    kdialog.arg(if folder { "--getexistingdirectory" } else { "--getopenfilename" }).arg(&start);
    if let Some((name, all)) = kinds {
        let all = all.join(" ");
        zenity.arg("--file-filter").arg(format!("{name} | {all}"));
        kdialog.arg(format!("{name} ({all})"));
    }
    [zenity, kdialog].into_iter().find_map(|mut program| {
        clean(&mut program);
        let said = program.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        // Uno es que se cerró sin elegir. Lo demás son errores.
        if !matches!(said.status.code(), Some(0 | 1)) {
            return None;
        }
        Some(said.stdout.split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| PathBuf::from(std::ffi::OsStr::from_bytes(l))).collect())
    })
}


/// El archivo de un enlace `file://`.
fn local(link: &str) -> Option<PathBuf> {
    let path = link.strip_prefix("file://")?.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(path.len()), 0);
    while i < path.len() {
        let hex = path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match hex.filter(|_| path[i] == b'%') {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(path[i]);
                i += 1;
            }
        }
    }
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&out)))
}

/// Descargas y el escritorio, con el nombre que tengan en el idioma del sistema.
pub fn usual_folders() -> Vec<PathBuf> {
    let list = std::fs::read_to_string(config().join("user-dirs.dirs")).unwrap_or_default();
    let mut all: Vec<PathBuf> = ["XDG_DOWNLOAD_DIR", "XDG_DESKTOP_DIR"].iter().filter_map(|name| named(&list, name, &home())).collect();
    all.push(home().join("Downloads"));
    all.dedup();
    all
}

/// Un renglón de `user-dirs.dirs`: `XDG_DOWNLOAD_DIR="$HOME/Descargas"`.
fn named(list: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let value = list.lines().find_map(|l| l.trim().strip_prefix(name)?.trim_start().strip_prefix('='))?.trim().trim_matches('"');
    match value.strip_prefix("$HOME") {
        Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
        None => value.starts_with('/').then(|| PathBuf::from(value)),
    }
}

/// Abre un enlace en el navegador.
pub fn open(target: &str) {
    let mut command = Command::new("xdg-open");
    command.arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    clean(&mut command);
    // Hay que esperarlo en algún lado, o queda como un proceso muerto en la lista.
    if let Ok(mut child) = command.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// AppImage cambia estas variables para lo suyo, y a otros programas los confunde.
pub fn clean(command: &mut Command) {
    for name in ["LD_LIBRARY_PATH", "APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
}

// ---------- Procesos ----------

/// En Linux no hay consola que esconder. Se aprovecha para que Soloist no quede sonando solo si
/// Fluify se cierra de golpe.
pub fn hide_console(command: &mut Command) {
    let parent = std::process::id();
    // SAFETY: entre crear el proceso y arrancar el programa solo se hacen dos llamadas al sistema.
    unsafe {
        command.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            // Por si Fluify se cerró justo antes.
            if libc::getppid() as u32 != parent {
                return Err(std::io::Error::other("Fluify ya no está"));
            }
            Ok(())
        });
    }
}

/// Ya se resolvió en `hide_console`.
pub struct Leash;

impl Leash {
    pub fn new(_: &Child) -> Option<Self> {
        Some(Self)
    }
}

fn door() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(crate::store::data_dir, PathBuf::from).join("fluify.sock")
}

/// Si ya hay un Fluify abierto, le pide que se muestre.
pub fn first_instance() -> bool {
    // AppImage deja abierto un archivo que lo mantiene en uso. Si pasara a los programas que abre
    // Fluify, como el navegador, seguiría en uso hasta que se cerraran.
    for file in 3..256 {
        // SAFETY: solo cambia una marca, y si el archivo no existe no hace nada.
        unsafe { libc::fcntl(file, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    if let Some(pid) = std::env::args().find_map(|a| a.strip_prefix(crate::instalador::AFTER)?.parse().ok()) {
        wait_exit(pid, Duration::from_secs(10));
    }
    let door = door();
    if let Ok(mut other) = UnixStream::connect(&door) {
        let _ = other.write_all(b"mostrar");
        return false;
    }
    // Nadie contesta: es de uno que se cerró de golpe.
    let _ = std::fs::remove_file(&door);
    if let Some(folder) = door.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Ok(listener) = UnixListener::bind(&door) {
        std::thread::spawn(move || {
            for visit in listener.incoming().flatten() {
                let mut asked = String::new();
                let _ = visit.set_read_timeout(Some(Duration::from_secs(1)));
                let _ = visit.take(16).read_to_string(&mut asked);
                if asked == "mostrar" {
                    crate::window::show();
                }
            }
        });
    }
    true
}

fn wait_exit(pid: u32, patience: Duration) {
    let since = std::time::Instant::now();
    while Path::new(&format!("/proc/{pid}")).exists() && since.elapsed() < patience {
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn memory_of(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("RssAnon:"))
        .and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok())
        .unwrap_or(0)
        * 1024
}

/// Las teclas multimedia llegan por el panel del escritorio: ver `panel.rs`.

// ---------- Inicio con el sistema ----------

fn autostart() -> PathBuf {
    config().join("autostart/fluify.desktop")
}

pub fn starts_with_windows() -> bool {
    autostart().is_file()
}

/// Que el escritorio abra, o no, este programa al iniciar sesión.
pub fn start_with_windows(program: &Path, on: bool) -> bool {
    let file = autostart();
    if !on {
        return !file.exists() || std::fs::remove_file(file).is_ok();
    }
    let program = crate::instalador::program().unwrap_or_else(|| program.to_owned());
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Fluify\nIcon=fluify\nExec={} {}\nX-GNOME-Autostart-enabled=true\n",
        quoted(&program),
        super::HIDDEN
    );
    file.parent().is_some_and(|f| std::fs::create_dir_all(f).is_ok()) && std::fs::write(file, text).is_ok()
}

/// Una ruta como la pide el renglón `Exec` de un acceso.
pub fn quoted(path: &Path) -> String {
    let mut out = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            // La barra va dos veces: una por las comillas y otra por el archivo.
            '"' | '`' | '$' | '\\' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

// ---------- Portapapeles ----------

/// Quien copia tiene que seguir ahí para que otro programa lo pegue.
static BOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

fn board<R>(f: impl FnOnce(&mut arboard::Clipboard) -> Option<R>) -> Option<R> {
    let mut board = BOARD.lock().ok()?;
    if board.is_none() {
        *board = arboard::Clipboard::new().ok();
    }
    f(board.as_mut()?)
}

pub fn copy(text: &str) {
    board(|b| b.set_text(text).ok());
}

pub fn paste() -> Option<String> {
    board(|b| b.get_text().ok())
}

// ---------- Idioma y hora ----------

pub fn language() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

fn calendar(seconds: i64) -> libc::tm {
    // SAFETY: `tm` es una estructura simple y las dos direcciones son válidas.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut t);
        t
    }
}

pub fn utc_offset() -> i64 {
    calendar(crate::hora::now()).tm_gmtoff
}

pub fn local_time() -> LocalTime {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let (at, t) = (since.as_millis() as i64, calendar(since.as_secs() as i64));
    #[cfg(feature = "simulado")]
    // La fecha inventada ya es la de esta PC.
    let (at, t) = super::pretended().map_or((at, t), |at| (at, calendar(at / 1000 - utc_offset())));
    LocalTime {
        year: t.tm_year + 1900,
        month: t.tm_mon as u16 + 1,
        day: t.tm_mday as u16,
        ms: (t.tm_hour as u64 * 3600 + t.tm_min as u64 * 60 + t.tm_sec as u64) * 1000 + at.rem_euclid(1000) as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entiende_las_carpetas_y_los_enlaces() {
        let list = "# comentario\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\nXDG_DOWNLOAD_DIR=\"/datos/Descargas\"\n";
        assert_eq!(named(list, "XDG_DOWNLOAD_DIR", Path::new("/home/a")), Some("/datos/Descargas".into()));
        assert_eq!(named(list, "XDG_DESKTOP_DIR", Path::new("/home/a")), Some("/home/a/Escritorio".into()));
        assert_eq!(local("file:///m%C3%BAsica/100%25%20m%C3%ADa.mp3"), Some("/música/100% mía.mp3".into()));
        assert_eq!(local("https://x"), None);
        assert_eq!(quoted(Path::new("/a b/50%$x")), r#""/a b/50%%\\$x""#);
    }
}
