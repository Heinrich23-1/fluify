//! Si Fluify se cierra de golpe, deja escrito dónde fue. Queda solo en esta PC.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use windows_sys::Win32::Foundation::{
    EXCEPTION_ACCESS_VIOLATION, EXCEPTION_ILLEGAL_INSTRUCTION, EXCEPTION_IN_PAGE_ERROR, EXCEPTION_INT_DIVIDE_BY_ZERO,
    EXCEPTION_STACK_OVERFLOW, SYSTEMTIME,
};
use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// Pasado este tamaño se empieza de nuevo.
const MOST: u64 = 64 * 1024;
/// Un pánico termina en un error de Windows, y un controlador puede arreglar solo los suyos:
/// no hace falta anotar más que estos por vez.
const TIMES: u8 = 3;
static WRITTEN: AtomicU8 = AtomicU8::new(0);

fn file() -> PathBuf {
    crate::store::data_dir().join("cierres.txt")
}

/// Desde acá, cualquier cierre inesperado queda anotado.
pub fn watch() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map_or_else(String::new, |l| format!("{}:{}", l.file(), l.line()));
        let why = info.payload_as_str().unwrap_or("sin mensaje");
        write(&format!("{place}\r\n  {why}"));
        WRITTEN.store(TIMES, Ordering::Relaxed);
    }));
    // Antes que nadie: en el hilo de la ventana, MinGW no deja llegar al aviso final de Windows.
    // SAFETY: la función vive mientras viva el programa.
    unsafe { AddVectoredExceptionHandler(0, Some(caught)) };
    #[cfg(feature = "simulado")]
    match std::env::var("FINGIDO_CAE").as_deref() {
        Ok("panico") => panic!("caída de prueba"),
        // SAFETY: lo mismo, en el hilo de la ventana.
        Ok("ventana") => unsafe { (std::hint::black_box(8_usize) as *mut u8).write_volatile(1) },
        Ok("memoria") => {
            // SAFETY: es la prueba de un acceso inválido, solo en la versión simulada.
            let _ = std::thread::spawn(|| unsafe { (std::hint::black_box(8_usize) as *mut u8).write_volatile(1) }).join();
        }
        _ => {}
    }
}

/// Lo que Windows corta por su cuenta, como un fallo del controlador de video.
unsafe extern "system" fn caught(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows entrega el registro completo, y vale durante esta llamada.
    let (code, at) = unsafe {
        let record = &*(*info).ExceptionRecord;
        (record.ExceptionCode, record.ExceptionAddress)
    };
    let fatal = matches!(
        code,
        EXCEPTION_ACCESS_VIOLATION | EXCEPTION_ILLEGAL_INSTRUCTION | EXCEPTION_IN_PAGE_ERROR | EXCEPTION_INT_DIVIDE_BY_ZERO | EXCEPTION_STACK_OVERFLOW
    );
    if fatal && WRITTEN.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| (n < TIMES).then_some(n + 1)).is_ok() {
        let (name, base) = module(at);
        write(&format!("error de Windows {:#010x} en {name}+{:#x}", code as u32, (at as usize).wrapping_sub(base)));
    }
    // Que Windows siga como siempre.
    0
}

/// Qué archivo tiene esa dirección, sin su carpeta, y dónde empieza.
fn module(at: *const std::ffi::c_void) -> (String, usize) {
    let mut base = std::ptr::null_mut();
    let mut path = [0_u16; 512];
    let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: solo se busca a quién pertenece la dirección, y el nombre entra en `path`.
    let len = unsafe {
        if GetModuleHandleExW(how, at.cast(), &mut base) == 0 {
            return ("?".into(), 0);
        }
        GetModuleFileNameW(base, path.as_mut_ptr(), path.len() as u32)
    };
    let path = String::from_utf16_lossy(&path[..len as usize]);
    (path.rsplit('\\').next().unwrap_or("?").to_owned(), base as usize)
}

fn write(what: &str) {
    // SAFETY: Windows completa la fecha.
    let t = unsafe {
        let mut t: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  Fluify {}  {what}\r\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, env!("CARGO_PKG_VERSION")
    );
    let path = file();
    let full = std::fs::metadata(&path).is_ok_and(|m| m.len() > MOST);
    let mut how = std::fs::OpenOptions::new();
    how.create(true).write(true).append(!full).truncate(full);
    // Si no se puede escribir, no hay nada más para hacer.
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut out) = how.open(&path) {
        let _ = std::io::Write::write_all(&mut out, line.as_bytes());
    }
}
