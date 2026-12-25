//! Lo que depende del sistema operativo.

/// Clase de la ventana, para encontrar la que ya esté abierta.
#[cfg(windows)]
pub const CLASS: &str = "FluifyVentana";

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::System::Com::{CoTaskMemFree, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_ALLOWMULTISELECT, OFN_NOCHANGEDIR, OPENFILENAMEW,
    };
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LocalFree, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NO_WINDOW, CreateMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };
    use windows_sys::Win32::Foundation::{RECT, SYSTEMTIME};
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::Threading::QueryFullProcessImageNameW;
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Downloads, SHGetKnownFolderPath, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState, ShellExecuteW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId, MSG, SW_SHOWNORMAL, ASFW_ANY, AllowSetForegroundWindow, PostMessageW,
        WM_HOTKEY,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        crypt(plain, true)
    }

    pub fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        crypt(sealed, false)
    }

    fn crypt(data: &[u8], seal: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        // SAFETY: `input` apunta a `data`, que vive toda la llamada. Windows reserva
        // `output`, que se copia y se libera con LocalFree, como pide la API.
        unsafe {
            let ok = if seal {
                CryptProtectData(
                    &input,
                    null(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    null_mut(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            };
            if ok == 0 {
                return None;
            }
            let copy = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            Some(copy)
        }
    }

    /// Pide una imagen con el explorador de Windows. Espera hasta que se elige o se cancela.
    pub fn choose_image() -> Option<PathBuf> {
        choose(crate::idioma::tr("Elige una imagen"), &format!("{}\0*.jpg;*.jpeg;*.png\0", crate::idioma::tr("Imágenes JPG y PNG")), false)?.into_iter().next()
    }

    pub fn choose_music() -> Option<Vec<PathBuf>> {
        let kinds: Vec<String> = crate::archivos::KINDS.iter().map(|k| format!("*.{k}")).collect();
        choose(crate::idioma::tr("Elige las canciones"), &format!("{}\0{}\0", crate::idioma::tr("Música"), kinds.join(";")), true)
    }

    fn choose(title: &str, kinds: &str, many: bool) -> Option<Vec<PathBuf>> {
        let (class, title, kinds) = (wide(super::CLASS), wide(title), wide(kinds));
        // Con varios archivos vienen todos los nombres juntos.
        let mut path = vec![0u16; if many { 1 << 18 } else { 4096 }];
        // SAFETY: las cadenas viven toda la llamada, y el tamaño es el de `path`.
        unsafe {
            // El explorador carga extensiones que lo necesitan.
            let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            let mut ask: OPENFILENAMEW = std::mem::zeroed();
            ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            ask.hwndOwner = FindWindowW(class.as_ptr(), null());
            ask.lpstrFilter = kinds.as_ptr();
            ask.lpstrTitle = title.as_ptr();
            ask.lpstrFile = path.as_mut_ptr();
            ask.nMaxFile = path.len() as u32;
            ask.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | if many { OFN_ALLOWMULTISELECT } else { 0 };
            let chosen = GetOpenFileNameW(&mut ask) != 0;
            if com >= 0 {
                CoUninitialize();
            }
            if !chosen {
                return None;
            }
        }
        // Uno solo viene con su ruta. Varios, la carpeta primero y después cada nombre.
        let mut parts = path.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| PathBuf::from(std::ffi::OsString::from_wide(p)));
        let first = parts.next()?;
        let names: Vec<PathBuf> = parts.map(|name| first.join(name)).collect();
        Some(if names.is_empty() { vec![first] } else { names })
    }

    /// El idioma de Windows, como "es-AR".
    pub fn language() -> String {
        let mut name = [0u16; 85];
        // SAFETY: el tamaño es el de `name`.
        let long = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16_lossy(&name[..(long.max(1) - 1) as usize])
    }

    /// Descargas y el escritorio, también si se movieron a otro disco o a OneDrive.
    pub fn usual_folders() -> Vec<PathBuf> {
        let known = |which| {
            // SAFETY: Windows reserva la cadena, que se copia y se libera.
            unsafe {
                let mut text = null_mut();
                let ok = SHGetKnownFolderPath(which, 0, null_mut(), &mut text) == 0;
                let path = (ok && !text.is_null()).then(|| {
                    let long = (0..).take_while(|i| *text.add(*i) != 0).count();
                    PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, long)))
                });
                CoTaskMemFree(text.cast());
                path
            }
        };
        let mut all: Vec<PathBuf> = [known(&FOLDERID_Downloads), known(&FOLDERID_Desktop)].into_iter().flatten().collect();
        all.extend(std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads")));
        all.dedup();
        all
    }

    /// Pide una carpeta, empezando por la que contiene a `near`.
    pub fn choose_folder(near: &Path, title: &str) -> Option<PathBuf> {
        crate::instalador::choose_folder(windows::Win32::Foundation::HWND(main_window()), near, title)
    }

    pub fn local_time() -> super::LocalTime {
        // SAFETY: Windows completa la fecha.
        let t = unsafe {
            let mut t: SYSTEMTIME = std::mem::zeroed();
            GetLocalTime(&mut t);
            #[cfg(feature = "simulado")]
            if let Some(at) = super::pretended() {
                use windows_sys::Win32::{Foundation::FILETIME, System::Time::FileTimeToSystemTime};
                let at = (at + 11_644_473_600_000) as u64 * 10_000;
                FileTimeToSystemTime(&FILETIME { dwLowDateTime: at as u32, dwHighDateTime: (at >> 32) as u32 }, &mut t);
            }
            t
        };
        let seconds = u64::from(t.wHour) * 3600 + u64::from(t.wMinute) * 60 + u64::from(t.wSecond);
        super::LocalTime { year: i32::from(t.wYear), month: t.wMonth, day: t.wDay, ms: seconds * 1000 + u64::from(t.wMilliseconds) }
    }

    /// La ventana de Fluify, para que los cuadros de Windows salgan encima.
    pub fn main_window() -> *mut core::ffi::c_void {
        // SAFETY: la cadena vive toda la llamada.
        unsafe { FindWindowW(wide(super::CLASS).as_ptr(), null()) }
    }

    /// Abre un enlace en el navegador.
    pub fn open(target: &str) {
        // SAFETY: las cadenas terminan en cero y viven hasta que vuelve la llamada.
        unsafe {
            ShellExecuteW(
                null_mut(),
                wide("open").as_ptr(),
                wide(target).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn hide_console(command: &mut Command) {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    /// Ata el proceso a Fluify: si Fluify se cierra o falla, Windows lo cierra también.
    pub struct Leash(HANDLE);

    // SAFETY: es un handle del núcleo, válido desde cualquier hilo.
    unsafe impl Send for Leash {}

    impl Leash {
        pub fn new(child: &Child) -> Option<Self> {
            // SAFETY: el tamaño corresponde a la estructura y el handle queda en `Self`.
            unsafe {
                let job = CreateJobObjectW(null(), null());
                if job.is_null() {
                    return None;
                }
                let leash = Self(job);
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let set = SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                );
                (set != 0 && AssignProcessToJobObject(job, child.as_raw_handle()) != 0)
                    .then_some(leash)
            }
        }
    }

    impl Drop for Leash {
        fn drop(&mut self) {
            // SAFETY: el handle es nuestro y solo se cierra aquí.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// `false` si ya había un Fluify abierto, y en ese caso lo trae al frente.
    pub fn first_instance() -> bool {
        // SAFETY: cadenas terminadas en cero. El mutex se deja abierto a propósito:
        // Windows lo suelta al terminar el proceso.
        unsafe {
            CreateMutexW(null(), 0, wide("Local\\FluifyUnico").as_ptr());
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            let window = FindWindowW(wide(super::CLASS).as_ptr(), null());
            if !window.is_null() {
                // Se muestra sola: puede estar escondida junto al reloj.
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(window, super::SHOW, 0, 0);
            }
            false
        }
    }

    /// Teclas multimedia, aunque la ventana no tenga el foco.
    pub fn media_keys(on_key: impl Fn(super::Key) + Send + 'static) {
        std::thread::spawn(move || {
            let keys = [
                (VK_MEDIA_PLAY_PAUSE, super::Key::Toggle),
                (VK_MEDIA_NEXT_TRACK, super::Key::Next),
                (VK_MEDIA_PREV_TRACK, super::Key::Previous),
            ];
            // SAFETY: los atajos se registran en este hilo, que es el que lee sus mensajes.
            unsafe {
                for (id, (key, _)) in keys.iter().enumerate() {
                    RegisterHotKey(null_mut(), id as i32, 0, u32::from(*key));
                }
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                    if message.message == WM_HOTKEY
                        && let Some((_, key)) = keys.get(message.wParam)
                    {
                        on_key(*key);
                    }
                }
            }
        });
    }

    /// Diferencia con la hora universal, en segundos, con el horario de verano si corresponde.
    pub fn utc_offset() -> i64 {
        // SAFETY: Windows completa la estructura.
        unsafe {
            let mut zone: TIME_ZONE_INFORMATION = std::mem::zeroed();
            let season = GetTimeZoneInformation(&mut zone);
            let extra = match season {
                1 => zone.StandardBias,
                2 => zone.DaylightBias,
                _ => 0,
            };
            -i64::from(zone.Bias + extra) * 60
        }
    }

    /// El juego que ocupa toda la pantalla ahora mismo: su proceso y su programa.
    pub fn full_screen_game() -> Option<(u32, String)> {
        // SAFETY: consultas a una ventana ajena. Si se cierra en el medio, fallan y no hay juego.
        unsafe {
            let window = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            if window.is_null() || pid == 0 || pid == std::process::id() {
                return None;
            }
            let mut area: RECT = std::mem::zeroed();
            let mut screen: MONITORINFO = std::mem::zeroed();
            screen.cbSize = size_of::<MONITORINFO>() as u32;
            if GetWindowRect(window, &mut area) == 0
                || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen) == 0
            {
                return None;
            }
            let all = screen.rcMonitor;
            if area.left > all.left || area.top > all.top || area.right < all.right || area.bottom < all.bottom {
                return None;
            }
            let path = path_of(pid)?;
            let mut state = 0;
            let exclusive = SHQueryUserNotificationState(&mut state) == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN;
            (exclusive || super::game_folder(&path) || known_game(&path)).then_some((pid, path))
        }
    }

    fn path_of(pid: u32) -> Option<String> {
        // SAFETY: el largo que se pasa es el del buffer, y el handle se cierra.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut text = [0u16; 1024];
            let mut long = text.len() as u32;
            let ok = QueryFullProcessImageNameW(process, 0, text.as_mut_ptr(), &mut long);
            CloseHandle(process);
            (ok != 0).then(|| String::from_utf16_lossy(&text[..long as usize]))
        }
    }

    /// Si ese proceso sigue abierto y es el mismo programa.
    pub fn still_open(pid: u32, path: &str) -> bool {
        path_of(pid).is_some_and(|p| p == path)
    }

    /// La lista de juegos que arma la Xbox Game Bar de Windows.
    fn known_game(path: &str) -> bool {
        // SAFETY: cadenas terminadas en cero, largos reales de cada buffer, y la llave se cierra.
        unsafe {
            let mut games = null_mut();
            let root = wide("System\\GameConfigStore\\Children");
            if RegOpenKeyExW(HKEY_CURRENT_USER, root.as_ptr(), 0, KEY_READ, &mut games) != 0 {
                return false;
            }
            let mut found = false;
            for i in 0..2000 {
                let mut name = [0u16; 256];
                let mut long = name.len() as u32;
                if RegEnumKeyExW(games, i, name.as_mut_ptr(), &mut long, null(), null_mut(), null_mut(), null_mut()) != 0 {
                    break;
                }
                let mut text = [0u16; 1024];
                let mut size = size_of_val(&text) as u32;
                let value = wide("MatchedExeFullPath");
                let read = RegGetValueW(games, name.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut size);
                let end = text.iter().position(|u| *u == 0).unwrap_or(0);
                if read == 0 && String::from_utf16_lossy(&text[..end]).eq_ignore_ascii_case(path) {
                    found = true;
                    break;
                }
            }
            RegCloseKey(games);
            found
        }
    }

    const STARTUP: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    /// Si Windows abre Fluify al iniciar sesión.
    pub fn starts_with_windows() -> bool {
        // SAFETY: solo se pregunta si el valor existe.
        unsafe {
            let (key, name) = (wide(STARTUP), wide("Fluify"));
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0
        }
    }

    /// Lo activa o lo saca. Devuelve si se pudo.
    pub fn start_with_windows(program: &Path, on: bool) -> bool {
        let command = wide(&format!("\"{}\" {}", program.display(), super::HIDDEN));
        let (key, name) = (wide(STARTUP), wide("Fluify"));
        // SAFETY: cadenas terminadas en cero, y el tamaño es el real, en bytes.
        unsafe {
            if on {
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), (command.len() * 2) as u32) == 0
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) == 0
            }
        }
    }

    /// Anota textos y números en una clave del usuario.
    pub fn register(key: &str, texts: &[(&str, &str)], numbers: &[(&str, u32)]) {
        let key = wide(key);
        // SAFETY: cadenas terminadas en cero, y cada tamaño es el real, en bytes.
        unsafe {
            for (name, text) in texts {
                let (name, text) = (wide(name), wide(text));
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, text.as_ptr().cast(), (text.len() * 2) as u32);
            }
            for (name, number) in numbers {
                let name = wide(name);
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_DWORD, (&raw const *number).cast(), 4);
            }
        }
    }

    /// Lee un texto anotado con `register`.
    pub fn registered(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut text = [0u16; 1024];
        let mut size = size_of_val(&text) as u32;
        // SAFETY: cadenas terminadas en cero, y `size` es el tamaño real en bytes.
        let read = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut size)
        };
        let end = text.iter().position(|u| *u == 0)?;
        (read == 0 && end > 0).then(|| String::from_utf16_lossy(&text[..end]))
    }

    /// Bytes libres en el disco de una carpeta, que puede no existir todavía.
    pub fn free_space(folder: &Path) -> Option<u64> {
        let place = folder.ancestors().find(|p| p.exists())?;
        let place = wide(&place.display().to_string());
        let mut free = 0;
        // SAFETY: cadena terminada en cero y un número propio donde escribir.
        let read = unsafe { GetDiskFreeSpaceExW(place.as_ptr(), &mut free, null_mut(), null_mut()) };
        (read != 0).then_some(free)
    }

    pub fn unregister(key: &str) {
        // SAFETY: cadena terminada en cero.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
    }

    /// Espera a que termine un proceso. Devuelve si terminó.
    pub fn wait_exit(pid: u32, patience: std::time::Duration) -> bool {
        // SAFETY: el handle es nuestro y se cierra.
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if process.is_null() {
                return true;
            }
            let ended = WaitForSingleObject(process, patience.as_millis() as u32) == WAIT_OBJECT_0;
            CloseHandle(process);
            ended
        }
    }

    const TEXT: u32 = 13;

    pub fn copy(text: &str) {
        let text = wide(text);
        // SAFETY: se reserva el tamaño exacto. Si Windows acepta la memoria, pasa a ser suya.
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return;
            }
            EmptyClipboard();
            let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
            let to = GlobalLock(memory).cast::<u16>();
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
                GlobalUnlock(memory);
                SetClipboardData(TEXT, memory);
            }
            CloseClipboard();
        }
    }

    pub fn paste() -> Option<String> {
        // SAFETY: se lee como mucho lo que mide la memoria, mientras está trabada.
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return None;
            }
            let memory = GetClipboardData(TEXT);
            let from = if memory.is_null() { null_mut() } else { GlobalLock(memory).cast::<u16>() };
            let text = (!from.is_null()).then(|| {
                let units = std::slice::from_raw_parts(from, GlobalSize(memory) / 2);
                let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
                let text = String::from_utf16_lossy(&units[..end]);
                GlobalUnlock(memory);
                text
            });
            CloseClipboard();
            text
        }
    }

    /// Memoria privada en uso, la misma cifra que enseña el Administrador de tareas.
    pub fn memory_of(pid: u32) -> u64 {
        // SAFETY: el tamaño que se pasa es el de la estructura, y el handle se cierra.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return 0;
            }
            let mut full: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let mut bytes = 0;
            if GetProcessMemoryInfo(process, (&raw mut full).cast(), size) != 0 {
                bytes = full.PrivateWorkingSetSize as u64;
            }
            if bytes == 0 {
                let mut basic: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
                let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                if GetProcessMemoryInfo(process, &mut basic, size) != 0 {
                    bytes = basic.WorkingSetSize as u64;
                }
            }
            CloseHandle(process);
            bytes
        }
    }
}

#[cfg(not(windows))]
#[path = "linux/sys.rs"]
mod imp;

/// Fecha y hora de esta PC.
pub struct LocalTime {
    pub year: i32,
    pub month: u16,
    pub day: u16,
    /// Milisegundos desde la medianoche.
    pub ms: u64,
}

/// Mensaje para que un Fluify ya abierto se muestre.
#[cfg(windows)]
pub const SHOW: u32 = 0x8000 + 3;

/// Mensaje del instalador para que Fluify se cierre.
#[cfg(windows)]
pub const QUIT: u32 = 0x8000 + 4;

/// Con este argumento arranca escondido, junto al reloj.
pub const HIDDEN: &str = "--oculto";

/// Carpetas donde las tiendas instalan juegos.
#[cfg(any(windows, test))]
fn game_folder(path: &str) -> bool {
    let path = path.to_lowercase().replace('/', "\\");
    // Fondos de pantalla animados: están en Steam y ocupan toda la pantalla.
    if path.contains("\\wallpaper_engine\\") {
        return false;
    }
    ["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ea games\\",
        "\\ubisoft game launcher\\games\\", "\\xboxgames\\", "\\battle.net games\\", "\\.minecraft\\", "\\roblox\\versions\\"]
        .iter()
        .any(|folder| path.contains(folder))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reconoce_carpetas_de_juegos() {
        assert!(super::game_folder(r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe"));
        assert!(!super::game_folder(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!super::game_folder(r"D:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"));
    }
}

/// Para las pruebas: una fecha inventada, en milisegundos desde 1970, que avanza sola.
#[cfg(feature = "simulado")]
fn pretended() -> Option<i64> {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let fake = std::env::var("FINGIDO_HOY").ok().filter(|f| !f.is_empty())?;
    Some(crate::hora::parse(&fake) * 1000 + START.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Toggle,
    Next,
    Previous,
}

pub use imp::*;
