//! El instalador. Es el mismo programa: si el archivo se llama "…instalador.exe" se
//! instala, y ya instalado sabe actualizarse y desinstalarse. Todo queda en la carpeta
//! del usuario, así que no pide permisos de administrador.

use crate::idioma::tr;
use crate::tf;
use crate::covers::Loader;
use crate::gpu::Gpu;
use crate::text::{LOGO, Style};
use crate::ui::{Align, Frame, OUT, OPEN, THEMES, Rect, Ui, curve, fade, id, mix, rect, rgb};
use crate::view::{ANY, CHECK, CLOSE, b, button, m, n, pill, toggle, warning};
use crate::{actualizar, store, sys};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const UPDATE: &str = "--actualizar";
/// Junto con `UPDATE`: no volver a abrir Fluify.
pub const STAY_CLOSED: &str = "--sin-abrir";
pub const REMOVE: &str = "--desinstalar";
/// Se lo pasa a Fluify para que cuente que se actualizó.
pub const UPDATED: &str = "--actualizado";
/// Proceso que hay que esperar que termine.
pub const AFTER: &str = "--despues-de=";

const WIDE: f32 = 720.;
const TALL: f32 = 470.;
/// Al instalar hay una opción más.
const TALLER: f32 = 526.;
const PROGRAM: &str = "Fluify.exe";
const NOTICES: &str = "LICENCIAS.txt";
/// Subcarpeta para `bulky`.
const EXTRAS: &str = "datos";
/// Lo que hace falta libre para instalar, con lugar para las portadas.
const NEEDED: u64 = 150 * 1024 * 1024;
const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Fluify";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    Install,
    /// Sin preguntas. `hidden`: sin mostrar nada. `open`: abrir Fluify al terminar.
    Update { hidden: bool, open: bool },
    Remove,
}

/// Qué tiene que hacer este programa, según su nombre y sus argumentos. `None`: ser Fluify.
pub fn wanted() -> Option<Task> {
    let has = |what: &str| std::env::args().any(|a| a == what);
    let name = std::env::current_exe().ok()?.file_stem()?.to_string_lossy().to_lowercase();
    if name.contains("instalador") {
        let open = !has(STAY_CLOSED);
        return Some(if has(UPDATE) { Task::Update { hidden: !open || has(sys::HIDDEN), open } } else { Task::Install });
    }
    has(REMOVE).then_some(Task::Remove)
}

/// Dónde está instalado, o dónde va si todavía no está.
fn folder() -> PathBuf {
    sys::registered(UNINSTALL, "InstallLocation").map_or_else(usual, PathBuf::from)
}

/// La carpeta de siempre, si no se elige otra.
fn usual() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("Programs").join("Fluify")
}

/// Dónde van las portadas y las actualizaciones bajadas, que son lo que más ocupa:
/// junto al programa si está en una carpeta elegida, y si no, con lo demás.
pub fn bulky() -> PathBuf {
    let own = folder();
    if own != usual() && installed_copy() { own.join(EXTRAS) } else { store::data_dir() }
}

/// Lo que se elige puede ser un disco entero o una carpeta con otras cosas: Fluify va en una propia.
fn inside(chosen: &Path) -> PathBuf {
    let own = chosen.file_name().is_some_and(|n| n.eq_ignore_ascii_case("fluify"));
    if own { chosen.to_owned() } else { chosen.join("Fluify") }
}

/// Este Fluify es el que puso el instalador, y no una copia suelta.
pub fn installed_copy() -> bool {
    let same = |a: &Path, b: &Path| matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b);
    std::env::current_exe().is_ok_and(|exe| same(&exe, &folder().join(PROGRAM)))
}

// ---------- El trabajo ----------

#[derive(Default)]
struct Progress {
    at: f32,
    text: &'static str,
    done: Option<std::result::Result<(), String>>,
}

type Shared = Arc<Mutex<Progress>>;

#[derive(Clone)]
struct Options {
    folder: PathBuf,
    desktop: bool,
    startup: bool,
    /// Al desinstalar, borrar también la cuenta y lo guardado.
    data: bool,
}

/// Cada paso se ve al menos un momento.
fn step(shared: &Shared, at: f32, text: &'static str, slow: bool) {
    {
        let mut p = shared.lock().unwrap();
        (p.at, p.text) = (at, text);
    }
    if slow {
        std::thread::sleep(Duration::from_millis(420));
    }
}

fn install(shared: &Shared, options: &Options, fresh: bool, slow: bool) -> std::result::Result<(), String> {
    step(shared, 0.12, tr("Cerrando Fluify"), slow);
    wait_for_caller();
    close_running()?;
    step(shared, 0.4, tr("Copiando el programa"), slow);
    let (target, before) = (options.folder.clone(), folder());
    let fail = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied => tf!("Windows no deja escribir en {}. Elige otra carpeta.", target.display()),
        std::io::ErrorKind::StorageFull => tr("No queda lugar en ese disco. Elige otro.").to_owned(),
        _ => tf!("No pude copiar Fluify en {}: {}", target.display(), e),
    };
    let program = std::env::current_exe().and_then(fs::read).map_err(fail)?;
    fs::create_dir_all(&target).map_err(fail)?;
    replace(&target.join(PROGRAM), &program).map_err(fail)?;
    let notices = concat!(include_str!("../LICENSE"), "\n\n", include_str!("../LICENCIAS-DE-TERCEROS.txt"));
    replace(&target.join(NOTICES), notices.as_bytes()).map_err(fail)?;
    step(shared, 0.75, if fresh { tr("Creando los accesos directos") } else { tr("Terminando") }, slow);
    let exe = target.join(PROGRAM);
    if fresh {
        let link = |place: Option<PathBuf>| place.ok_or(()).and_then(|p| shortcut(&p, &exe).map_err(drop));
        link(menu_link()).map_err(|()| tr("No pude crear el acceso directo del menú Inicio.").to_owned())?;
        if options.desktop {
            link(desktop_link()).map_err(|()| tr("No pude crear el acceso directo del escritorio.").to_owned())?;
        }
        sys::start_with_windows(&exe, options.startup);
    } else if sys::starts_with_windows() {
        sys::start_with_windows(&exe, true);
    }
    register(&exe, program.len() + notices.len());
    if before != target {
        clear(&before);
        // Se vuelven a bajar en la carpeta nueva.
        let _ = fs::remove_dir_all(store::data_dir().join("caratulas"));
    }
    step(shared, 1., tr("Listo"), slow);
    if slow {
        std::thread::sleep(Duration::from_millis(450));
    }
    Ok(())
}

/// Saca de una carpeta solo lo que puso Fluify. Si había algo más, queda.
fn clear(folder: &Path) {
    // Windows no deja borrar un programa abierto, pero sí mudarlo dentro del mismo disco.
    if fs::remove_file(folder.join(PROGRAM)).is_err() {
        let old = std::env::temp_dir().join(format!("fluify-{}.tmp", std::process::id()));
        if fs::rename(folder.join(PROGRAM), old).is_err() {
            let _ = fs::rename(folder.join(PROGRAM), folder.join("Fluify.viejo"));
        }
    }
    let _ = fs::remove_file(folder.join(NOTICES));
    let extras = folder.join(EXTRAS);
    for own in ["caratulas", "actualizacion"] {
        let _ = fs::remove_dir_all(extras.join(own));
    }
    let _ = fs::remove_dir(extras);
    let _ = fs::remove_dir(folder);
}

fn remove(shared: &Shared, options: &Options) -> std::result::Result<(), String> {
    step(shared, 0.25, tr("Cerrando Fluify"), true);
    close_running()?;
    step(shared, 0.55, tr("Quitando los accesos directos"), true);
    sys::start_with_windows(Path::new(""), false);
    for link in [menu_link(), desktop_link()].into_iter().flatten() {
        let _ = fs::remove_file(link);
    }
    step(shared, 0.85, tr("Borrando el programa"), true);
    let _ = std::env::set_current_dir(std::env::temp_dir());
    let target = folder();
    clear(&target);
    let _ = fs::remove_dir_all(store::data_dir().join("actualizacion"));
    if options.data {
        // El reproductor puede tardar un momento en soltar sus archivos.
        for _ in 0..12 {
            if !store::data_dir().exists() || fs::remove_dir_all(store::data_dir()).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    sys::unregister(UNINSTALL);
    step(shared, 1., tr("Listo"), true);
    if target.join(PROGRAM).exists() {
        return Err(tr("Windows no me dejó borrar el programa. Cierra Fluify e inténtalo de nuevo.").into());
    }
    if options.data && store::data_dir().exists() {
        return Err(tf!("Fluify ya no está, pero quedaron archivos en {}.", store::data_dir().display()));
    }
    Ok(())
}

/// Escribe al lado y cambia de una vez. Insiste: el programa viejo puede estar cerrándose.
fn replace(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let fresh = file.with_extension("nuevo");
    fs::write(&fresh, bytes)?;
    let mut tries = 0;
    loop {
        match fs::rename(&fresh, file) {
            Ok(()) => return Ok(()),
            Err(e) if tries == 40 => {
                let _ = fs::remove_file(&fresh);
                return Err(e);
            }
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
        tries += 1;
    }
}

/// El Fluify que abrió este instalador termina de cerrarse.
fn wait_for_caller() {
    if let Some(pid) = std::env::args().find_map(|a| a.strip_prefix(AFTER)?.parse().ok()) {
        sys::wait_exit(pid, Duration::from_secs(10));
    }
}

fn close_running() -> std::result::Result<(), String> {
    let class = HSTRING::from(sys::CLASS);
    // Las versiones anteriores a la 0.4 no conocen `QUIT`, pero sí el cierre común.
    for (message, patience) in [(sys::QUIT, 2500), (WM_CLOSE, 8000)] {
        // SAFETY: la cadena vive toda la llamada; si la ventana se cierra en el medio, el mensaje se pierde.
        let pid = unsafe {
            let Ok(window) = FindWindowW(&class, None) else { return Ok(()) };
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            let _ = PostMessageW(Some(window), message, WPARAM(0), LPARAM(0));
            pid
        };
        if sys::wait_exit(pid, Duration::from_millis(patience)) {
            return Ok(());
        }
    }
    Err(tr("Fluify sigue abierto. Ciérralo desde el ícono junto al reloj e inténtalo de nuevo.").into())
}

fn known(which: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows reserva la cadena, que se copia y se libera.
    unsafe {
        let path = SHGetKnownFolderPath(which, KF_FLAG_DEFAULT, None).ok()?;
        let copy = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0.cast()));
        copy
    }
}

fn menu_link() -> Option<PathBuf> {
    Some(known(&FOLDERID_Programs)?.join("Fluify.lnk"))
}

fn desktop_link() -> Option<PathBuf> {
    Some(known(&FOLDERID_Desktop)?.join("Fluify.lnk"))
}

fn shortcut(link: &Path, program: &Path) -> Result<()> {
    if let Some(parent) = link.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let home = HSTRING::from(program.parent().unwrap_or(program));
    let program = HSTRING::from(program);
    // SAFETY: COM se abre y se cierra en este hilo, y las cadenas viven toda la función.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let made = (|| {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell.SetPath(&program)?;
            shell.SetWorkingDirectory(&home)?;
            shell.SetDescription(&HSTRING::from(tr("Tu música de Spotify, liviana")))?;
            shell.SetIconLocation(&program, 0)?;
            shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
        })();
        if com.is_ok() {
            CoUninitialize();
        }
        made
    }
}

/// Cuadro de Windows para elegir una carpeta. `None` si se cancela.
pub fn choose_folder(owner: HWND, start: &Path, title: &str) -> Option<PathBuf> {
    // SAFETY: COM se abre y se cierra en este hilo, y Windows reserva la cadena, que se copia y se libera.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let chosen = (|| {
            let ask: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            ask.SetOptions(ask.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            ask.SetTitle(&HSTRING::from(title))?;
            if let Some(near) = start.ancestors().skip(1).find(|p| p.exists())
                && let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(near), None)
            {
                let _ = ask.SetFolder(&item);
            }
            ask.Show(Some(owner))?;
            let path = ask.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let copy = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            Ok::<_, Error>(copy.ok().map(PathBuf::from))
        })();
        if com.is_ok() {
            CoUninitialize();
        }
        chosen.ok().flatten()
    }
}

/// Lo anota en la lista de programas de Windows, con cómo desinstalarlo.
fn register(exe: &Path, size: usize) {
    let quoted = format!("\"{}\"", exe.display());
    sys::register(
        UNINSTALL,
        &[
            ("DisplayName", "Fluify"),
            ("DisplayVersion", actualizar::CURRENT),
            ("Publisher", "Fluify"),
            ("DisplayIcon", &quoted),
            ("InstallLocation", &exe.parent().unwrap_or(exe).display().to_string()),
            ("UninstallString", &format!("{quoted} {REMOVE}")),
            ("URLInfoAbout", &actualizar::page()),
        ],
        &[("EstimatedSize", (size / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)],
    );
}

fn open_fluify(extra: &[&str]) {
    let _ = std::process::Command::new(folder().join(PROGRAM)).args(extra).current_dir(folder()).spawn();
}

// ---------- La ventana ----------

#[derive(Clone, Copy, Debug)]
enum Act {
    Go,
    Folder,
    Again,
    Desktop,
    Startup,
    Data,
    Finish,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Ask,
    Work,
    Done,
}

struct Win {
    gpu: Gpu,
    ui: Ui<Act>,
    task: Task,
    stage: Stage,
    since: Instant,
    born: Instant,
    last: Instant,
    options: Options,
    shared: Shared,
    problem: String,
    /// Bytes libres donde se va a instalar.
    free: Option<u64>,
    /// Hay que abrir el cuadro de Windows para elegir la carpeta.
    choosing: bool,
    quit: bool,
}

thread_local!(static WIN: RefCell<Option<Win>> = const { RefCell::new(None) });

fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Hace el trabajo sin mostrar nada.
fn quietly(open: bool) {
    let options = Options { folder: folder(), desktop: false, startup: false, data: false };
    let done = install(&Shared::default(), &options, false, false);
    // Si falló sigue estando la versión de antes, y se vuelve a abrir esa.
    if open {
        open_fluify(if done.is_ok() { &[UPDATED, sys::HIDDEN] } else { &[sys::HIDDEN] });
    }
}

pub fn run(task: Task) -> Result<()> {
    if let Task::Update { hidden: true, open } = task {
        quietly(open);
        return Ok(());
    }
    // SAFETY: creación normal de una ventana y su bucle de mensajes, todo en este hilo.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("FluifyInstalador");
        RegisterClassW(&WNDCLASSW {
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default(),
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(handle),
            ..Default::default()
        });
        let mut desk = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut desk).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
        let tall = if task == Task::Install { TALLER } else { TALL };
        let (room_w, room_h) = (desk.right - desk.left, desk.bottom - desk.top);
        let zoom = (GetDpiForSystem() as f32 / 96.).min(room_w as f32 / WIDE).min(room_h as f32 / tall);
        let (w, h) = ((WIDE * zoom) as i32, (tall * zoom) as i32);
        let title = HSTRING::from(if task == Task::Remove { tr("Desinstalar Fluify") } else { tr("Instalar Fluify") });
        let window = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &title,
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            desk.left + (room_w - w) / 2,
            desk.top + (room_h - h) / 2,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corner).cast(), 4);
        let mut gpu = Gpu::new(window)?;
        gpu.resize(w as u32, h as u32)?;
        let mut ui = Ui::new(Loader::idle());
        ui.scale = zoom;
        ui.theme = &THEMES[0];
        let now = Instant::now();
        let mut win = Win {
            gpu,
            ui,
            task,
            stage: Stage::Ask,
            since: now,
            born: now,
            last: now,
            options: Options { folder: folder(), desktop: true, startup: sys::starts_with_windows(), data: false },
            shared: Shared::default(),
            problem: String::new(),
            free: sys::free_space(&folder()),
            choosing: false,
            quit: false,
        };
        if let Task::Update { .. } = task {
            win.work();
        }
        win.frame();
        WIN.set(Some(win));
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    WIN.take();
                    return Ok(());
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            // Fuera de `with`: mientras el cuadro está abierto siguen llegando mensajes.
            if with(|win| std::mem::take(&mut win.choosing)) == Some(true) {
                let start = with(|win| win.options.folder.clone()).unwrap_or_default();
                if let Some(chosen) = choose_folder(window, &start, tr("¿Dónde instalar Fluify?")) {
                    with(|win| {
                        win.options.folder = inside(&chosen);
                        win.free = sys::free_space(&win.options.folder);
                    });
                }
            }
            let quit = with(|win| {
                win.advance();
                win.frame();
                win.quit
            });
            if quit == Some(true) {
                let _ = DestroyWindow(window);
                continue;
            }
            // Siempre hay algo moviéndose, pero minimizado no hace falta dibujar.
            let wait = if IsIconic(window).as_bool() { 200 } else { 6 };
            MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32);
    match message {
        WM_DESTROY => {
            // SAFETY: llamada sin argumentos por referencia.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // A mitad de camino no se corta.
        WM_CLOSE => {
            with(|win| win.quit |= win.stage != Stage::Work);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            with(|win| {
                let s = win.ui.scale;
                win.ui.mouse = (x / s, y / s);
                win.ui.inside = true;
            });
        }
        WM_LBUTTONDOWN => {
            with(|win| win.ui.press());
        }
        WM_LBUTTONUP => {
            with(|win| {
                if let Some(act) = win.ui.release() {
                    win.act(act);
                }
            });
        }
        WM_KEYDOWN => {
            with(|win| match VIRTUAL_KEY(w.0 as u16) {
                VK_RETURN if win.stage == Stage::Ask && win.task != Task::Remove => win.act(Act::Go),
                VK_RETURN if win.stage == Stage::Done => win.act(Act::Finish),
                VK_ESCAPE if win.stage != Stage::Work => win.quit = true,
                _ => {}
            });
        }
        // Donde no hay botones, la ventana se arrastra.
        WM_NCHITTEST => {
            let mut at = POINT { x: x as i32, y: y as i32 };
            // SAFETY: ventana propia y un punto válido.
            let _ = unsafe { ScreenToClient(window, &mut at) };
            let free = with(|win| {
                let s = win.ui.scale;
                win.ui.mouse = (at.x as f32 / s, at.y as f32 / s);
                win.ui.inside = true;
                win.ui.cursor() == 0
            });
            return LRESULT(if free == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_SETCURSOR if l.0 & 0xffff == HTCLIENT as isize => {
            // SAFETY: cursor que trae Windows.
            unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    // SAFETY: se reenvía el mensaje tal como llegó.
    unsafe { DefWindowProcW(window, message, w, l) }
}

impl Win {
    fn act(&mut self, act: Act) {
        match act {
            Act::Go if self.task == Task::Install && self.free.is_some_and(|f| f < NEEDED) => self.choosing = true,
            Act::Go => self.work(),
            Act::Folder => self.choosing = true,
            Act::Again => (self.stage, self.choosing) = (Stage::Ask, true),
            Act::Desktop => self.options.desktop ^= true,
            Act::Startup => self.options.startup ^= true,
            Act::Data => self.options.data ^= true,
            Act::Finish => {
                if self.task == Task::Install && self.problem.is_empty() {
                    open_fluify(&[]);
                }
                self.quit = true;
            }
            Act::Close => self.quit = true,
        }
    }

    fn work(&mut self) {
        (self.stage, self.since) = (Stage::Work, Instant::now());
        self.problem.clear();
        self.shared = Shared::default();
        let (shared, task) = (self.shared.clone(), self.task);
        let options = self.options.clone();
        std::thread::spawn(move || {
            let result = match task {
                Task::Remove => remove(&shared, &options),
                task => install(&shared, &options, task == Task::Install, true),
            };
            shared.lock().unwrap().done = Some(result);
        });
    }

    fn advance(&mut self) {
        if self.stage != Stage::Work {
            return;
        }
        let Some(done) = self.shared.lock().unwrap().done.take() else { return };
        (self.stage, self.since) = (Stage::Done, Instant::now());
        match done {
            Ok(()) if matches!(self.task, Task::Update { .. }) => {
                open_fluify(&[UPDATED]);
                self.quit = true;
            }
            Ok(()) => {}
            Err(e) => self.problem = e,
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.034);
        self.last = now;
        let (w, h) = self.gpu.size;
        let s = self.ui.scale;
        self.ui.begin(w as f32 / s, h as f32 / s, dt);
        self.draw();
        self.ui.end();
        self.gpu.upload(&mut self.ui.uploads);
        let frame = Frame { size: [w as f32, h as f32], mouse: [self.ui.mouse.0 * s, self.ui.mouse.1 * s], wall: [0.; 4] };
        let drawn = self.gpu.draw(&frame, self.ui.theme.bg, &self.ui.quads, &self.ui.cuts);
        // Si la placa de video se reinició, el próximo cuadro lo vuelve a intentar.
        let _ = drawn.and_then(|()| self.gpu.present());
    }

    fn draw(&mut self) {
        let ui = &mut self.ui;
        let th = ui.theme;
        let time = ui.time;
        let x = ui.w / 2.;
        let removing = self.task == Task::Remove;
        let (goal, text) = {
            let p = self.shared.lock().unwrap();
            (p.at, p.text)
        };
        let working = self.stage == Stage::Work;
        let good = self.stage == Stage::Done && self.problem.is_empty();
        let level = ui.ease_from(id("avance"), 0., if good { 1. } else if working { goal } else { 0. }, 4.);

        // Luz verde que respira, más fuerte a medida que avanza.
        let breath = (time * 1.1).sin() * 0.5 + 0.5;
        let lit = if removing { 0.12 * (1. - level) } else { 0.13 + 0.03 * breath + 0.1 * level };
        ui.glow(rect(x - 520., -430. - 20. * breath, 1040., 1000.), fade(th.g, lit));
        skyline(ui, if removing { 1. - level } else { 0.35 + 0.65 * level });

        // La línea que se abre, como la portada de Fluify.
        let come = ui.since(self.born, 0.1, 1.1);
        let line = curve(OPEN, (come / 0.45).min(1.));
        let open = curve(OPEN, ((come - 0.45) / 0.55).clamp(0., 1.));
        let work = ui.ease(id("trabajando"), if working || self.stage == Stage::Done { 1. } else { 0. }, 7.);
        let y = mix(118., 176., work);
        let size = mix(118., 150., work);
        let slit = rect(x - 170. * line, y - size * 0.62 * open - 1.5, 340. * line, size * 1.24 * open + 3.);
        if open < 1. {
            ui.fill(rect(slit.x, y - 1.5, slit.w, 3.), 1.5, fade(th.g, 1. - open));
        }
        // Ondas que salen del logo mientras trabaja, y una grande al terminar.
        if work > 0.01 && !removing {
            for i in 0..3 {
                let t = (time * 0.45 + i as f32 / 3.).fract();
                let r = size * mix(0.55, 1.35, t);
                let a = 0.3 * (1. - t) * (t * 8.).min(1.) * work * if self.stage == Stage::Done { 0.35 } else { 1. };
                ui.stroke(rect(x - r, y - r, r * 2., r * 2.), r, 1.5, fade(th.g, a));
            }
        }
        if good && !removing {
            let t = ui.since(self.since, 0., 0.9);
            let r = size * mix(0.5, 3.2, curve(OUT, t));
            ui.stroke(rect(x - r, y - r, r * 2., r * 2.), r, mix(9., 1., t), fade(th.g, 0.7 * (1. - t)));
        }
        let shake = if removing && working { (time * 58.).sin() * 3.5 * (1. - level) } else { 0. };
        let gone = if removing { level } else { 0. };
        ui.clipped(slit, 0., |ui| {
            ui.group(1. - gone, (shake, -20. * gone), mix(1.35, 1., open) * (1. - 0.2 * gone), (x, y), |ui| {
                if work > 0.02 && !removing {
                    // El logo se llena de verde como un vaso.
                    ui.icon(LOGO, x, y, size, 0., fade(th.tx, 0.13 * work));
                    ui.group(1. - work, (0., 0.), 1., (0., 0.), |ui| ui.logo(x, y, size));
                    if level > 0.995 {
                        ui.logo(x, y, size);
                    } else {
                        ui.filled(LOGO, x, y, size, level, th.g);
                    }
                } else {
                    ui.logo(x, y, size);
                }
            });
        });
        if gone > 0. && gone < 1. {
            for i in 0..14 {
                let spread = |k: f32| (i as f32 * k).fract();
                let t = ((gone - spread(0.37) * 0.35) / 0.65).clamp(0., 1.);
                let puff = size * mix(0.3, 0.9, t);
                let at = (x + (spread(0.618) - 0.5) * size, y + (spread(0.445) - 0.5) * size - 60. * t);
                ui.glow(rect(at.0 - puff / 2., at.1 - puff / 2., puff, puff), fade(th.t2, 0.35 * (1. - t) * (t * 6.).min(1.)));
            }
        }

        let words = ui.since(self.born, 0.75, 0.6);
        let ask = curve(OUT, words) * (1. - work);
        if ask > 0.01 {
            ui.group(ask, (0., (1. - ask) * 16.), 1., (0., 0.), |ui| ask_page(ui, x, self.task, &self.options, self.free, !working));
        }
        if work > 0.01 {
            // Al actualizar, Fluify se abre solo: no hay nada más que tocar.
            let over = self.stage == Stage::Done && !(good && matches!(self.task, Task::Update { .. }));
            let title = match (self.stage, self.task) {
                (Stage::Done, _) if !self.problem.is_empty() => tr("No se pudo"),
                (Stage::Done, Task::Remove) => tr("Fluify ya no está en esta PC"),
                (Stage::Done, Task::Install) => tr("Ya puedes escuchar"),
                (_, Task::Remove) => tr("Desinstalando"),
                (_, Task::Update { .. }) => tr("Actualizando Fluify"),
                _ => tr("Instalando"),
            };
            ui.group(work, (0., (1. - work) * 16.), 1., (0., 0.), |ui| {
                ui.label(x, 300., title, b(32.), th.tx, ANY, Align::Center);
                if !over {
                    ui.label(x, 336., text, n(16.), th.t2, ANY, Align::Center);
                    let bar = rect(x - 150., 366., 300., 5.);
                    ui.fill(bar, 2.5, th.tr);
                    ui.fill(rect(bar.x, bar.y, (bar.w * level).max(5.), 5.), 2.5, th.g);
                    return;
                }
                let (note, c) = match (self.problem.as_str(), self.task) {
                    ("", Task::Remove) => (tr("Gracias por probarlo."), th.t2),
                    ("", _) => (tr("Cuando salga una versión nueva, se actualiza sola."), th.t2),
                    (e, _) => (e, warning(ui)),
                };
                for (i, l) in ui.wrap(note, n(16.), 520., 2).iter().enumerate() {
                    ui.label(x, 336. + i as f32 * 22., l, n(16.), c, ANY, Align::Center);
                }
                let (text, icon, act) = match (self.task, self.problem.is_empty()) {
                    (Task::Install, false) => (tr("Elegir otra carpeta"), None, Act::Again),
                    (Task::Remove, _) | (_, false) => (tr("Cerrar"), None, Act::Finish),
                    _ => (tr("Abrir Fluify"), Some(CHECK), Act::Finish),
                };
                centered(ui, x, 390., text, icon, true, act);
            });
        }
        if self.stage != Stage::Work && !self.quit {
            button(ui, ui.w - 28., 28., 36., CLOSE, 15., 1.9, th.t2, None, Act::Close);
        }
    }
}

/// Barras de sonido al pie, como un horizonte.
pub fn skyline<A: Clone>(ui: &mut Ui<A>, force: f32) {
    let time = ui.time;
    let c = ui.theme.g;
    let count = 60;
    let each = ui.w / count as f32;
    for i in 0..count {
        let k = i as f32;
        // Más bajas al medio, donde está el texto.
        let side = ((k + 0.5) / count as f32 * 2. - 1.).abs();
        let h = 6. + 70. * force * crate::view::swell(time, k) * mix(0.25, 1., side * side);
        ui.fill(rect(k * each + 2., ui.h - h, each - 4., h + 4.), 3., fade(c, mix(0.1, 0.34, side)));
    }
}

fn centered(ui: &mut Ui<Act>, x: f32, y: f32, text: &str, icon: Option<&'static str>, strong: bool, act: Act) {
    let st = if strong { Style { weight: crate::text::Weight::Bold, ..m(16.) } } else { m(16.) };
    let w = ui.measure(text, st) + 48. + if icon.is_some() { 26. } else { 0. };
    pill(ui, x - w / 2., y, 50., text, icon, strong, act);
}

/// La carpeta elegida, con el lugar libre de su disco.
fn place(ui: &mut Ui<Act>, r: Rect, folder: &Path, free: Option<u64>) {
    let th = ui.theme;
    let key = id("carpeta");
    let hot = ui.hit(key, r, Act::Folder);
    let k = ui.ease(key, f32::from(u8::from(hot)), 16.);
    ui.fill(r, 12., fade(th.ov, 0.45 + 0.55 * k));
    let change = ui.measure(tr("Cambiar"), m(15.));
    ui.write(r.right() - 18. - change, r.center().1, tr("Cambiar"), m(15.), th.g, ANY);
    let room = r.w - change - 54.;
    let path = shorten(&folder.display().to_string(), |t| ui.measure(t, m(15.)) <= room);
    ui.write(r.x + 18., r.y + 18., &path, m(15.), th.tx, ANY);
    let (note, c) = match free {
        Some(f) if f < NEEDED => (tf!("Quedan {} libres: no alcanza. Elige otro disco.", amount(f)), warning(ui)),
        Some(f) => (tf!("{} libres en ese disco", amount(f)), th.t2),
        None => (tr("No pude ver cuánto lugar queda en ese disco").to_owned(), th.t2),
    };
    ui.write(r.x + 18., r.y + 38., &note, n(13.), c, room);
}

fn amount(bytes: u64) -> String {
    let mb = bytes as f64 / (1024. * 1024.);
    if mb < 1024. { format!("{mb:.0} MB") } else if mb < 10240. { format!("{:.1} GB", mb / 1024.).replace('.', if crate::idioma::now() == "en" { "." } else { "," }) } else { format!("{:.0} GB", mb / 1024.) }
}

/// Saca carpetas del medio hasta que la ruta entre: importan el disco y el final.
fn shorten(path: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    let parts: Vec<&str> = path.split('\\').collect();
    let mut text = path.to_owned();
    for skip in 1..parts.len().saturating_sub(1) {
        if fits(&text) {
            break;
        }
        text = format!("{}\\…\\{}", parts[0], parts[1 + skip..].join("\\"));
    }
    text
}

fn ask_page(ui: &mut Ui<Act>, x: f32, task: Task, options: &Options, free: Option<u64>, live: bool) {
    let th = ui.theme;
    let removing = task == Task::Remove;
    let choice = |ui: &mut Ui<Act>, y: f32, text: &str, on: bool, act: Act| {
        let w = if removing { 450. } else { 470. };
        let r = rect(x - w / 2., y, w, 44.);
        let key = id(("opción", text));
        let hot = ui.hit(key, r, act);
        let k = ui.ease(key, f32::from(u8::from(hot)), 16.);
        ui.fill(r, 12., fade(th.ov, 0.45 + 0.55 * k));
        ui.write(r.x + 18., r.center().1, text, m(15.), th.tx, ANY);
        toggle(ui, r.right() - 58., r.y + 9., on, act);
    };
    if removing {
        ui.label(x, 216., tr("¿Desinstalar Fluify?"), b(32.), th.tx, ANY, Align::Center);
        ui.label(x, 252., tr("Tus listas y tu música siguen en Spotify."), n(16.), th.t2, ANY, Align::Center);
        choice(ui, 288., tr("Borrar también mi cuenta y mis etiquetas"), options.data, Act::Data);
    } else {
        ui.label(x, 210., "fluify", b(46.), rgb(0xffffff), ANY, Align::Center);
        ui.label(x, 246., tr("Tu música de Spotify, liviana."), n(16.), th.t2, ANY, Align::Center);
        place(ui, rect(x - 235., 272., 470., 54.), &options.folder, free);
        choice(ui, 332., tr("Acceso directo en el escritorio"), options.desktop, Act::Desktop);
        choice(ui, 382., tr("Abrir junto con Windows"), options.startup, Act::Startup);
    }
    if !live {
        return;
    }
    if removing {
        let yes = ui.measure(tr("Desinstalar"), Style { weight: crate::text::Weight::Bold, ..m(16.) }) + 48.;
        let no = ui.measure(tr("Cancelar"), m(16.)) + 48.;
        let left = x - (yes + no + 10.) / 2.;
        pill(ui, left, 356., 50., tr("Desinstalar"), None, true, Act::Go);
        pill(ui, left + yes + 10., 356., 50., tr("Cancelar"), None, false, Act::Close);
    } else {
        centered(ui, x, 440., tr("Instalar"), None, true, Act::Go);
        ui.label(x, 506., &tf!("Versión {}. No pide permisos de administrador.", actualizar::CURRENT), n(13.), th.t2, ANY, Align::Center);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siempre_va_en_una_carpeta_propia() {
        assert_eq!(inside(Path::new("/juegos")), Path::new("/juegos/Fluify"));
        assert_eq!(inside(Path::new("/juegos/fluify")), Path::new("/juegos/fluify"));
        assert_eq!(inside(Path::new("/")), Path::new("/Fluify"));
    }

    #[test]
    fn acorta_las_rutas_por_el_medio() {
        let short = |most: usize| shorten(r"C:\Users\Alguien\AppData\Local\Programs\Fluify", |t| t.chars().count() <= most);
        assert_eq!(short(80), r"C:\Users\Alguien\AppData\Local\Programs\Fluify");
        assert_eq!(short(30), r"C:\…\Local\Programs\Fluify");
        assert_eq!(short(5), r"C:\…\Fluify");
    }

    #[test]
    fn dice_el_lugar_libre() {
        assert_eq!(amount(90 << 20), "90 MB");
        assert_eq!(amount(1536 << 20), "1,5 GB");
        assert_eq!(amount(120 << 30), "120 GB");
    }
}
