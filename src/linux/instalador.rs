//! En Linux, Fluify es un solo archivo AppImage. No se instala: la primera vez que se abre deja su
//! acceso en el menú de programas, y para actualizarse se reemplaza a sí mismo.

use crate::store;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const UPDATED: &str = "--actualizado";
/// Con el número del Fluify que se está cerrando: hay que esperarlo.
pub const AFTER: &str = "--despues-de=";
const REMOVE: &str = "--quitar-del-menu";

const ICON: &[u8] = include_bytes!("../../empaque/fluify.png");

pub enum Task {
    Remove,
}

pub fn wanted() -> Option<Task> {
    std::env::args().any(|a| a == REMOVE).then_some(Task::Remove)
}

pub fn run(task: Task) -> io::Result<()> {
    let Task::Remove = task;
    crate::sys::start_with_windows(Path::new(""), false);
    for file in [entry(), icon()] {
        match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Dónde van las portadas y las actualizaciones.
pub fn bulky() -> PathBuf {
    store::data_dir()
}

/// El archivo AppImage que se abrió. `None` si Fluify corre suelto.
pub fn program() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}

/// Si Fluify puede reemplazarse solo.
pub fn installed_copy() -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Some(folder) = program().and_then(|p| std::ffi::CString::new(p.parent()?.as_os_str().as_bytes()).ok()) else { return false };
    // SAFETY: la ruta termina en cero y vive toda la llamada.
    unsafe { libc::access(folder.as_ptr(), libc::W_OK) == 0 }
}

/// Pone la versión nueva en el lugar de esta. Si `open`, la abre, y espera a que esta se cierre.
pub fn replace(fresh: &Path, open: bool, hidden: bool) -> io::Result<()> {
    let program = program().ok_or(io::ErrorKind::NotFound)?;
    let near = program.with_extension("nuevo");
    fs::copy(fresh, &near)?;
    fs::set_permissions(&near, fs::Permissions::from_mode(0o755))?;
    // El archivo viejo sigue existiendo para el Fluify que lo tiene abierto.
    fs::rename(&near, &program)?;
    if open {
        let mut next = Command::new(&program);
        crate::sys::clean(&mut next);
        next.arg(UPDATED).arg(format!("{AFTER}{}", std::process::id()));
        if hidden {
            next.arg(crate::sys::HIDDEN);
        }
        next.spawn()?;
    }
    Ok(())
}

fn share() -> PathBuf {
    store::data_dir().parent().map(Path::to_owned).unwrap_or_default()
}

fn entry() -> PathBuf {
    share().join("applications/fluify.desktop")
}

fn icon() -> PathBuf {
    share().join("icons/hicolor/256x256/apps/fluify.png")
}

/// Deja a Fluify en el menú de programas, o corrige su acceso si el archivo cambió de lugar.
pub fn settle() {
    let Some(program) = program() else { return };
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Fluify\nComment={}\nExec={}\nIcon={}\nTerminal=false\n\
         Categories=AudioVideo;Audio;Player;\nStartupWMClass=fluify\n",
        crate::idioma::tr("Reproductor liviano para tu cuenta de Spotify"),
        crate::sys::quoted(&program),
        // Con la ruta entera se ve enseguida: por el nombre, KDE lo busca en una lista que ya armó.
        icon().display()
    );
    let put = |file: PathBuf, bytes: &[u8]| {
        if fs::read(&file).is_ok_and(|old| old == bytes) {
            return;
        }
        if file.parent().is_some_and(|f| fs::create_dir_all(f).is_ok()) {
            let _ = fs::write(file, bytes);
        }
    };
    put(icon(), ICON);
    put(entry(), text.as_bytes());
}
