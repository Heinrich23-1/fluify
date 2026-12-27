//! La ventana: mensajes de Windows, y dibujar solo cuando hace falta.

use crate::idioma::tr;
use crate::tf;
use crate::app::{self, Act, App, Field};
use crate::covers::Loader;
use crate::gpu::Gpu;
use crate::ui::{Frame, Slide, THEMES, Ui, curve};
use crate::{juego, medidor, mini, sys, view};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const WAKE: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
/// Cuánto tarda en abrirse el círculo del tema nuevo.
const REVEAL: f32 = 0.9;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Qué es ahora la ventana.
static SHAPE: AtomicU8 = AtomicU8::new(FULL);
const FULL: u8 = 0;
const MINI: u8 = 1;
const BAR: u8 = 2;
/// Mensaje que manda Windows cuando la barra de tareas se vuelve a crear.
static TASKBAR: AtomicU32 = AtomicU32::new(0);

/// Ocupa toda la pantalla.
static WHOLE: AtomicBool = AtomicBool::new(false);

fn whole() -> bool {
    WHOLE.load(Ordering::Relaxed)
}

fn shape() -> u8 {
    SHAPE.load(Ordering::Relaxed)
}

struct Win {
    window: HWND,
    gpu: Gpu,
    ui: Ui<Act>,
    app: App,
    last: Instant,
    /// Hay algo nuevo que mostrar.
    dirty: bool,
    reveal: Option<(Instant, (f32, f32))>,
    high: Option<u16>,
    tracking: bool,
    /// Se está eligiendo texto con el mouse en ese campo.
    marking: Option<Field>,
    /// Clics seguidos sobre un texto, cuándo fue el último y dónde.
    taps: (u8, Instant, (f32, f32)),
    /// Escala de Windows para esta pantalla.
    zoom: f32,
    /// Cómo estaba la ventana antes del modo juego.
    before: Option<WINDOWPLACEMENT>,
    /// Cómo estaba antes de la pantalla completa.
    framed: Option<WINDOWPLACEMENT>,
    /// Dónde quedaron el mini reproductor y la barra la última vez.
    spots: [Option<(i32, i32)>; 2],
    hidden: bool,
    /// Hay un ícono junto al reloj.
    icon: bool,
    /// Dónde estaba el mouse al empezar el modo ambiente.
    anchor: Option<(f32, f32)>,
}

thread_local!(static WIN: RefCell<Option<Win>> = const { RefCell::new(None) });

fn wake() {
    let window = HWND(WINDOW.load(Ordering::Relaxed) as _);
    // SAFETY: si la ventana ya no existe, Windows devuelve un error y no pasa nada.
    let _ = unsafe { PostMessageW(Some(window), WAKE, WPARAM(0), LPARAM(0)) };
}

pub fn complain(text: &str) {
    // SAFETY: las cadenas viven toda la llamada.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Fluify"), MB_ICONERROR) };
}

impl Win {
    fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        // Si no entra lo mínimo, se achica todo en vez de cortarse.
        let wanted = self.zoom * (1. + self.app.account.size as f32 / 100.);
        let fit = (w as f32 / wanted / 1040.).min(h as f32 / wanted / 640.).clamp(0.4, 1.);
        let scale = if shape() == FULL { wanted * fit } else { self.zoom };
        if scale != self.ui.scale {
            self.ui.scale = scale;
            self.ui.text.clear();
        }
        self.gpu.resize(w, h)
    }

    fn dress(&mut self) {
        let theme = &THEMES[self.app.theme()];
        self.ui.theme = theme;
        let dark = BOOL::from(!theme.light);
        let to = |c: [f32; 4]| {
            let b = |v: f32| (v * 255.).round() as u32;
            COLORREF(b(c[0]) | b(c[1]) << 8 | b(c[2]) << 16)
        };
        let (bar, text) = (to(theme.bg), to(theme.tx));
        // SAFETY: cada valor vive toda la llamada y se pasa su tamaño. Windows 10 no
        // conoce el color de la barra y devuelve un error que no importa.
        unsafe {
            let set = |what, value: *const core::ffi::c_void| {
                let _ = DwmSetWindowAttribute(self.window, what, value, 4);
            };
            set(DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast());
            set(DWMWA_CAPTION_COLOR, (&raw const bar).cast());
            set(DWMWA_TEXT_COLOR, (&raw const text).cast());
            // Windows 11 le dibuja una línea alrededor a cada ventana.
            let none = DWMWA_COLOR_NONE;
            set(DWMWA_BORDER_COLOR, (&raw const none).cast());
        }
        let _ = self.gpu.use_glass(theme.glass);
    }

    fn frame(&mut self) {
        let now = Instant::now();
        // Tras un rato quieta, el primer cuadro no puede saltearse la animación.
        let dt = now.duration_since(self.last).as_secs_f32().min(0.034);
        self.last = now;
        for (tier, slots) in self.ui.covers.growth() {
            let done = self.gpu.grow(tier, slots);
            self.ui.covers.grown(tier, done);
        }
        for loaded in self.app.covers.drain(..) {
            self.ui.covers.arrived(loaded, &mut self.ui.uploads);
        }
        for url in std::mem::take(&mut self.ui.covers.lost) {
            self.app.lost_cover(url);
        }
        let cover = self.app.now.item.as_ref().map_or("", |i| i.cover.as_str());
        let cover = if cover.is_empty() { self.app.library.recent.first().map_or("", |t| t.cover.as_str()) } else { cover };
        self.ui.covers.backdrop(cover);
        if let Some((_, from)) = self.app.theme_change.take() {
            self.gpu.keep();
            self.reveal = Some((now, from));
            self.dress();
        }
        // SAFETY: consulta simple de una ventana propia.
        self.app.maximized = unsafe { IsZoomed(self.window) }.as_bool();
        let (w, h) = self.gpu.size;
        let s = self.ui.scale;
        self.ui.begin(w as f32 / s, h as f32 / s, dt);
        self.ui.still = self.app.game.on || self.app.account.calm;
        self.ui.calm = self.app.account.calm;
        self.ui.leaving.clone_from(&self.app.leaving);
        self.ui.settle(self.app.settled);
        self.ui.clear = 0.5 + self.app.account.glass as f32 / 100.;
        // La música propia suena desde Fluify, y la de Spotify desde Soloist.
        let from = if self.app.is_own_playing() || crate::ecualizador::working() { std::process::id() } else { self.app.now.pid };
        medidor::follow(from, self.app.now.playing && self.app.away.is_none() && !self.app.account.waves_off && !self.app.account.calm && !self.app.game.on);
        if self.app.game.on {
            juego::draw(&self.app, &mut self.ui);
        } else if self.app.mini {
            mini::draw(&self.app, &mut self.ui);
            view::notice(&self.app, &mut self.ui);
        } else {
            view::draw(&mut self.app, &mut self.ui);
        }
        if let Some((since, from)) = self.reveal {
            let t = since.elapsed().as_secs_f32() / REVEAL;
            if t < 1. && !self.app.account.calm {
                let far = |a: f32, size: f32| a.max(size - a);
                let most = far(from.0, self.ui.w).hypot(far(from.1, self.ui.h));
                self.ui.old_theme(from, most * curve([0.6, 0., 0.2, 1.], t));
                self.ui.moving = true;
            } else {
                self.reveal = None;
                self.gpu.forget();
            }
        }
        self.ui.end();
        self.dirty = false;
        self.gpu.upload(&mut self.ui.uploads);
        let theme = self.ui.theme;
        let frame = Frame {
            size: [w as f32, h as f32],
            mouse: [self.ui.mouse.0 * s, self.ui.mouse.1 * s],
            wall: [0., theme.wall[0], theme.wall[1], theme.wall[2]],
        };
        let done = self
            .gpu
            .draw(&frame, theme.bg, &self.ui.quads, &self.ui.cuts)
            .and_then(|()| self.gpu.present());
        if done.is_err() {
            self.revive();
        }
        self.point();
    }

    /// La placa de video se reinició: se arma todo otra vez.
    fn revive(&mut self) {
        let size = self.gpu.size;
        if let Ok(gpu) = Gpu::new(self.window) {
            self.gpu = gpu;
            let _ = self.gpu.resize(size.0, size.1);
            self.ui.covers.forget();
            self.ui.text.clear();
            self.reveal = None;
            self.dress();
        }
        self.dirty = true;
    }

    fn point(&self) {
        let shape = match self.ui.cursor() {
            1 => IDC_HAND,
            2 => IDC_IBEAM,
            3 => IDC_SIZENS,
            4 => IDC_SIZEWE,
            _ => IDC_ARROW,
        };
        // SAFETY: cursores que trae Windows.
        unsafe {
            if self.app.ambient.is_some() {
                SetCursor(None);
            } else if self.ui.inside {
                SetCursor(LoadCursorW(None, shape).ok());
            }
        }
    }

    fn slide(&mut self, last: bool) {
        let Some((what, area)) = self.ui.slide else { return };
        let (x, y) = self.ui.mouse;
        // La zona sensible tiene cuatro unidades de más a cada lado.
        let across = (x - area.x - 4.) / (area.w - 8.);
        match what {
            Slide::Seek if last => self.app.seek(across),
            Slide::Seek => {}
            Slide::Volume => self.app.volume(across, last),
            Slide::Fade => self.app.fade_to(across, last),
            Slide::Band(i) => self.app.band_to(i, 1. - (y - area.y - crate::ajustes::EDGE) / (area.h - 2. * crate::ajustes::EDGE), last),
            Slide::Glass => self.app.adjust(false, across, last),
            Slide::Size => {
                self.app.adjust(true, across, last);
                if last {
                    let (w, h) = self.gpu.size;
                    let _ = self.resize(w, h);
                }
            }
            Slide::Column { nth, from, free, dated } => self.app.widen(nth, x - from, free, dated, last),
            Slide::Scroll(id) => self.ui.drag_scroll(id, (y - area.y) / area.h),
        }
        self.dirty = true;
    }

    fn click(&mut self) {
        self.slide(true);
        if let Some(act) = self.ui.release() {
            let from_search = matches!(act, Act::Focus(_));
            self.app.click = self.ui.mouse;
            if !from_search && self.app.finder.is_none() && self.app.step == 0 {
                self.app.focus = None;
            }
            if let Act::Song(..) = act {
                // SAFETY: consulta simple del teclado.
                let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0.into()) } < 0;
                self.app.held = (held(VK_CONTROL), held(VK_SHIFT));
            }
            self.app.act(act);
        }
        self.dirty = true;
    }

    /// Se apretó sobre un campo: el cursor va a esa letra. Dos veces elige la palabra, y tres, todo.
    fn touch_text(&mut self) {
        let Some(&Act::Focus(field)) = self.ui.field_here() else { return };
        let at = self.letter(field);
        // SAFETY: consulta simple del teclado.
        let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
        let (count, last, from) = self.taps;
        let to = self.ui.mouse;
        let again = last.elapsed() < Duration::from_millis(450) && (from.0 - to.0).hypot(from.1 - to.1) < 5.;
        let count = if again { count % 3 + 1 } else { 1 };
        self.taps = (count, Instant::now(), to);
        let keep = shift && self.app.focus == Some(field);
        self.app.focus = Some(field);
        let input = self.app.inputs.get_mut(&field).unwrap();
        match count {
            3 => input.choose_all(),
            2 => input.choose_word(at),
            _ => {
                input.put(at, keep);
                self.marking = Some(field);
            }
        }
    }

    /// Qué letra de ese campo está bajo el mouse.
    fn letter(&mut self, field: Field) -> usize {
        let Some((from, style)) = self.app.written.borrow().get(&field).copied() else { return 0 };
        let text = &self.app.inputs[&field].text;
        let x = self.ui.mouse.0 - from;
        let ends = text.char_indices().map(|(i, _)| i).chain([text.len()]);
        let mut near = (f32::MAX, 0);
        for (n, end) in ends.enumerate() {
            let gap = (self.ui.measure(&text[..end], style) - x).abs();
            if gap < near.0 {
                near = (gap, n);
            }
        }
        near.1
    }

    /// Termina de desplazarse con la rueda apretada. Devuelve si se estaba haciendo.
    fn settle(&mut self) -> bool {
        let was = self.ui.roam.take().is_some();
        if was {
            // SAFETY: llamada sin argumentos.
            let _ = unsafe { ReleaseCapture() };
            self.dirty = true;
        }
        was
    }

    /// Cierra el menú abierto si el mouse está afuera, para que el clic llegue a lo de atrás.
    fn leave_menu(&mut self, second: bool) {
        let a = &self.app;
        let typing = a.menu.as_ref().is_some_and(|m| m.lists);
        let menu = (a.menu.is_some() || a.list_menu.is_some()) && self.ui.under() == crate::ui::id("fuera menu");
        if menu && (second || !typing) {
            self.app.act(Act::MenuClose);
        } else {
            return;
        }
        // Lo que se puede tocar sale de lo último que se dibujó.
        self.frame();
    }

    /// Suelta lo que se arrastra, donde esté el mouse.
    fn land(&mut self) {
        let act = self.ui.drop();
        self.app.click = self.ui.mouse;
        if let Some(act) = act {
            self.app.act(act);
        }
        self.app.drag = None;
        self.dirty = true;
    }

    /// Devuelve si la tecla ya se usó.
    fn key(&mut self, key: VIRTUAL_KEY) -> bool {
        // SAFETY: consulta simple del teclado.
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
        // SAFETY: igual que arriba.
        let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
        self.dirty = true;
        if self.app.skip_intro() {
            return true;
        }
        if self.settle() {
            return true;
        }
        // Estas dos y la barra espaciadora no cortan el modo ambiente.
        if key == VK_F11 && !self.app.mini && !self.app.game.on {
            self.app.act(Act::Full);
            return true;
        }
        if ctrl && key == VK_M {
            self.app.toggle_mute();
            return true;
        }
        if !matches!(key, VK_SPACE | VK_CONTROL | VK_SHIFT) && self.app.wake() {
            return true;
        }
        if ctrl && key == VK_K {
            self.app.toggle_search();
            return true;
        }
        if ctrl && key == VK_F {
            if self.app.look_here() {
                self.ui.to_top(view::main_scroll(&self.app));
            }
            return true;
        }
        match key {
            VK_ESCAPE => {
                self.app.escape();
                if self.ui.dragging {
                    self.ui.drop();
                }
            }
            VK_RETURN => self.app.enter(),
            VK_UP | VK_DOWN if self.app.finder.is_some() => {
                self.app.search_key(if key == VK_UP { -1 } else { 1 });
            }
            _ => {
                let typing = self.app.focus;
                let Some(input) = self.app.input() else {
                    match key {
                        VK_SPACE => self.app.toggle(),
                        VK_RIGHT if ctrl => self.app.skip(true),
                        VK_LEFT if ctrl => self.app.skip(false),
                        VK_BACK => self.app.retreat(),
                        VK_A if ctrl => self.app.pick_all(),
                        VK_Z if ctrl && !matches!(self.app.undo, Some(crate::fila::Undo::Again { .. })) => self.app.act(Act::Undo),
                        VK_J if ctrl => self.app.act(Act::Shelf),
                        _ => return false,
                    }
                    return true;
                };
                match key {
                    VK_LEFT => input.go(-1, ctrl, shift),
                    VK_RIGHT => input.go(1, ctrl, shift),
                    VK_HOME => input.go(isize::MIN, false, shift),
                    VK_END => input.go(isize::MAX, false, shift),
                    VK_BACK => input.erase(false, ctrl),
                    VK_DELETE => input.erase(true, ctrl),
                    // En Windows en español también es Ctrl + E.
                    VK_A | VK_E if ctrl => input.choose_all(),
                    VK_C | VK_X if ctrl => {
                        if let Some(range) = input.chosen() {
                            sys::copy(&input.text[range]);
                            if key == VK_X {
                                input.cut();
                            }
                        }
                    }
                    VK_V if ctrl => input.insert(sys::paste().unwrap_or_default().trim()),
                    _ => return false,
                }
                if typing == Some(Field::Search) {
                    self.app.typed();
                }
            }
        }
        true
    }

    fn char(&mut self, unit: u16) {
        // Los emojis llegan en dos mensajes.
        let text = match (self.high.take(), unit) {
            (_, 0xd800..0xdc00) => {
                self.high = Some(unit);
                return;
            }
            (Some(high), 0xdc00..0xe000) => String::from_utf16_lossy(&[high, unit]),
            _ => String::from_utf16_lossy(&[unit]),
        };
        if text.chars().all(char::is_control) {
            return;
        }
        let search = self.app.focus == Some(Field::Search);
        if let Some(input) = self.app.input() {
            input.insert(&text);
            if search {
                self.app.typed();
            }
            self.dirty = true;
        }
    }
}

/// `try_borrow`: Windows puede mandar mensajes mientras se está dibujando.
fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32);
    let used = match message {
        WM_DESTROY => {
            // SAFETY: llamada sin argumentos por referencia.
            unsafe { PostQuitMessage(0) };
            Some(true)
        }
        WM_SIZE => with(|win| {
            if w.0 as u32 == SIZE_MINIMIZED {
                win.gpu.rest();
                return true;
            }
            win.app.touched = Instant::now();
            let _ = win.resize(x as u16 as u32, y as u16 as u32);
            win.reveal = None;
            let glass = win.ui.theme.glass;
            let _ = win.gpu.use_glass(glass);
            win.frame();
            true
        }),
        // Sin barra ni borde de Windows: Fluify dibuja hasta el filo.
        WM_NCCALCSIZE if w.0 != 0 && shape() == FULL => {
            // SAFETY: con este mensaje y `w` distinto de cero, `l` apunta a esta estructura.
            unsafe {
                if IsZoomed(window).as_bool() {
                    // Maximizada, Windows la hace más grande que la pantalla.
                    let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    let area = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                    if GetMonitorInfoW(MonitorFromRect(area, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool() {
                        *area = screen.rcWork;
                        // Una línea libre deja salir a la barra de tareas que se esconde sola.
                        if screen.rcWork == screen.rcMonitor {
                            area.bottom -= 1;
                        }
                    }
                }
            }
            return LRESULT(0);
        }
        WM_NCACTIVATE if shape() == FULL => {
            // SAFETY: con -1, Windows cambia el foco sin dibujar su barra.
            return unsafe { DefWindowProcW(window, message, w, LPARAM(-1)) };
        }
        WM_DPICHANGED => {
            // SAFETY: con este mensaje, `l` apunta a la posición que propone Windows.
            let r = unsafe { *(l.0 as *const RECT) };
            with(|win| {
                win.zoom = (w.0 & 0xffff) as f32 / 96.;
                let size = win.gpu.size;
                let _ = win.resize(size.0, size.1);
            });
            // SAFETY: ventana propia.
            unsafe {
                let _ = SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            Some(true)
        }
        WM_GETMINMAXINFO if shape() == FULL => {
            // SAFETY: con este mensaje, `l` apunta a una estructura que se puede escribir.
            unsafe {
                let zoom = GetDpiForWindow(window) as f32 / 96.;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize =
                    POINT { x: (760. * zoom) as i32, y: (500. * zoom) as i32 };
            }
            Some(true)
        }
        WM_MOUSEMOVE => with(|win| {
            let before = (win.ui.hovered(), win.ui.inside);
            let s = win.ui.scale;
            let to = (x / s, y / s);
            // Windows avisa a veces sin que el mouse se haya movido.
            if win.app.ambient.is_some_and(|a| a.elapsed() > Duration::from_millis(800)) {
                let from = *win.anchor.get_or_insert(to);
                if (from.0 - to.0).hypot(from.1 - to.1) > 6. {
                    win.app.wake();
                }
            } else {
                win.anchor = None;
                if to != win.ui.mouse {
                    win.app.touched = Instant::now();
                }
            }
            win.ui.mouse = to;
            win.ui.inside = true;
            // En Escenario, bajar por una lista achica lo de arriba.
            if win.app.account.layout == 2 && win.ui.roam.is_some_and(|r| to.1 - r.from.1 > 12.) {
                win.app.low = true;
            }
            if let Some(field) = win.marking {
                let at = win.letter(field);
                win.app.inputs.get_mut(&field).unwrap().put(at, true);
                win.dirty = true;
            }
            if !win.tracking {
                win.tracking = true;
                let mut ask = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                // SAFETY: estructura completa.
                let _ = unsafe { TrackMouseEvent(&mut ask) };
            }
            win.slide(false);
            if let Some(act) = win.ui.pull() {
                win.app.click = to;
                win.app.act(act);
                // No había nada para llevar.
                win.ui.dragging = win.app.drag.is_some();
            }
            // El brillo del vidrio sigue al mouse; en los otros temas solo importa qué toca.
            win.dirty |= win.ui.theme.glass || before != (win.ui.hovered(), true) || win.app.step == 0 && win.app.view.place.source.is_none();
            win.point();
            true
        }),
        WM_MOUSELEAVE => with(|win| {
            win.tracking = false;
            win.ui.inside = win.ui.slide.is_some();
            win.dirty = true;
            true
        }),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => with(|win| {
            if win.app.wake() {
                win.dirty = true;
                return true;
            }
            // Arriba están los botones de la ventana, que siguen andando.
            if win.ui.mouse.1 > 30. && win.app.skip_intro() {
                win.dirty = true;
                return true;
            }
            if win.settle() {
                return true;
            }
            win.leave_menu(false);
            // SAFETY: ventana propia. Así el arrastre sigue aunque el mouse salga.
            unsafe { SetCapture(window) };
            win.ui.press();
            win.slide(false);
            win.touch_text();
            win.dirty = true;
            true
        }),
        WM_LBUTTONUP => {
            let used = with(|win| {
                win.marking = None;
                if win.ui.dragging { win.land() } else { win.click() }
                true
            });
            // SAFETY: llamada sin argumentos.
            let _ = unsafe { ReleaseCapture() };
            used
        }
        // Windows le dio el mouse a otra ventana: lo que se arrastraba queda donde estaba.
        WM_CAPTURECHANGED => with(|win| {
            win.marking = None;
            win.ui.roam = None;
            if win.app.drag.take().is_some() {
                win.ui.drop();
                win.dirty = true;
            }
            true
        }),
        WM_RBUTTONUP => with(|win| {
            if win.ui.dragging || win.settle() || win.app.wake() {
                return true;
            }
            win.leave_menu(true);
            if let Some(act) = win.ui.secondary() {
                win.app.click = win.ui.mouse;
                win.app.act(act);
            }
            win.dirty = true;
            true
        }),
        // Con la rueda: un toque la deja puesta hasta el próximo clic, y apretada dura hasta soltarla.
        WM_MBUTTONDOWN => with(|win| {
            if !win.settle() && !win.app.wake() && !win.ui.dragging && win.ui.slide.is_none() && win.ui.start_roam() {
                // SAFETY: ventana propia. Así sigue aunque el mouse salga.
                unsafe { SetCapture(window) };
            }
            win.dirty = true;
            true
        }),
        WM_MBUTTONUP => with(|win| {
            if win.ui.roam.is_some_and(|r| r.moved || r.since.elapsed() > Duration::from_millis(400)) {
                win.settle();
            }
            true
        }),
        WM_MOUSEWHEEL => with(|win| {
            win.settle();
            let by = (w.0 >> 16 & 0xffff) as i16 as f32 / 120.;
            win.dirty |= win.app.wake();
            let a = &mut win.app;
            let stage = a.account.layout == 2 && a.step == 0 && !a.covered() && !a.mini;
            // En Escenario, bajar primero achica lo de arriba, y subir del todo lo agranda.
            if stage && (by < 0. && !a.low || by > 0. && a.low && !win.ui.can_rise()) {
                a.low = by < 0.;
                win.dirty = true;
            } else {
                win.dirty |= win.ui.wheel(-by * 110.);
            }
            true
        }),
        // Los botones laterales del mouse. Se usan al apretar, como en los navegadores.
        WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => with(|win| {
            win.dirty = true;
            if win.app.wake() || win.app.skip_intro() || win.settle() || win.ui.dragging || win.ui.slide.is_some() {
                return true;
            }
            if w.0 >> 16 & 0xffff == usize::from(XBUTTON2) {
                win.app.advance();
            } else {
                win.app.retreat();
            }
            true
        }),
        WM_XBUTTONUP => Some(true),
        // Algunos teclados y mouses mandan esto en vez de los botones.
        WM_APPCOMMAND if matches!(l.0 >> 16 & 0xfff, 1 | 2) => with(|win| {
            win.dirty = true;
            if l.0 >> 16 & 0xfff == 2 { win.app.advance() } else { win.app.retreat() }
            true
        }),
        // Alt + ← y Alt + →.
        WM_SYSKEYDOWN if matches!(VIRTUAL_KEY(w.0 as u16), VK_LEFT | VK_RIGHT) => with(|win| {
            win.dirty = true;
            if VIRTUAL_KEY(w.0 as u16) == VK_RIGHT { win.app.advance() } else { win.app.retreat() }
            true
        }),
        // Donde no hay botones, la barra y el mini reproductor se pueden arrastrar.
        WM_NCHITTEST => {
            let mut at = POINT { x: x as i32, y: y as i32 };
            let mut client = RECT::default();
            // SAFETY: ventana propia, un punto y un rectángulo válidos.
            let zoomed = unsafe {
                let _ = ScreenToClient(window, &mut at);
                let _ = GetClientRect(window, &mut client);
                IsZoomed(window).as_bool()
            };
            if whole() {
                return LRESULT(HTCLIENT as isize);
            }
            if shape() == FULL {
                let edge = with(|win| (win.zoom * 6.) as i32).unwrap_or(6);
                if !zoomed && let Some(side) = border(at, client, edge) {
                    with(|win| {
                        win.ui.inside = false;
                        win.dirty = true;
                    });
                    return LRESULT(side as isize);
                }
                let place = with(|win| {
                    let s = win.ui.scale;
                    let to = (at.x as f32 / s, at.y as f32 / s);
                    if win.app.ambient.is_some() || to.1 > 90. {
                        return HTCLIENT;
                    }
                    let before = std::mem::replace(&mut win.ui.mouse, to);
                    let was = std::mem::replace(&mut win.ui.inside, true);
                    let place = if win.ui.hovered() == view::MAXIMIZE_KEY {
                        HTMAXBUTTON
                    } else if view::on_rail(&win.app, &win.ui, to.0) {
                        // Si contara como barra de la ventana, la lateral se cerraría al ir al logo.
                        HTCLIENT
                    } else if win.ui.cursor() == 0 && win.ui.slide.is_none() {
                        HTCAPTION
                    } else {
                        HTCLIENT
                    };
                    if place == HTCLIENT {
                        (win.ui.mouse, win.ui.inside) = (before, was);
                    } else {
                        if to != before {
                            win.app.touched = Instant::now();
                        }
                        win.dirty = true;
                    }
                    place
                });
                return LRESULT(place.unwrap_or(HTCLIENT) as isize);
            }
            let free = with(|win| {
                let s = win.ui.scale;
                win.ui.mouse = (at.x as f32 / s, at.y as f32 / s);
                win.ui.inside = true;
                win.dirty = true;
                win.ui.cursor() == 0
            });
            return LRESULT(if free == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_NCMOUSEMOVE => {
            let mut ask = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            // SAFETY: estructura completa.
            let _ = unsafe { TrackMouseEvent(&mut ask) };
            None
        }
        WM_NCMOUSELEAVE => with(|win| {
            win.ui.inside = win.tracking;
            win.dirty = true;
            true
        }),
        // Maximizar lo maneja Fluify; Windows solo le agrega sus acomodos.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w.0 as u32 == HTMAXBUTTON => with(|win| {
            win.ui.press();
            win.dirty = true;
            true
        }),
        WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => with(|win| {
            win.click();
            true
        }),
        WM_HOTKEY => with(|win| {
            win.dirty = true;
            juego::shortcut(&mut win.app, w.0.wrapping_sub(juego::FIRST as usize));
            true
        }),
        WM_KEYDOWN => with(|win| win.key(VIRTUAL_KEY(w.0 as u16))),
        WM_CHAR => with(|win| {
            win.char(w.0 as u16);
            true
        }),
        WM_SETCURSOR if l.0 & 0xffff == HTCLIENT as isize => with(|win| {
            win.point();
            true
        }),
        WM_ERASEBKGND => Some(true),
        WM_PAINT => {
            // SAFETY: avisa a Windows que ya no hay nada pendiente de pintar.
            let _ = unsafe { ValidateRect(Some(window), None) };
            with(|win| win.dirty = true);
            Some(true)
        }
        TRAY => {
            match l.0 as u32 {
                WM_LBUTTONUP => {
                    // SAFETY: consulta simple.
                    let seen = unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() };
                    hide(window, seen);
                }
                WM_RBUTTONUP => menu(window),
                _ => {}
            }
            Some(true)
        }
        WM_ENDSESSION => with(|win| {
            win.app.keep();
            true
        }),
        sys::QUIT => with(|win| {
            win.app.quit = true;
            true
        }),
        sys::SHOW => {
            hide(window, false);
            Some(true)
        }
        m if m != 0 && m == TASKBAR.load(Ordering::Relaxed) => with(|win| {
            win.icon = false;
            true
        }),
        WAKE => with(|win| win.dirty = true).map(|()| true),
        _ => None,
    };
    if used == Some(true) {
        return LRESULT(isize::from(message == WM_ERASEBKGND || message == WM_SETCURSOR));
    }
    // SAFETY: se reenvía el mensaje tal como llegó.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Qué borde o esquina toca el punto, para cambiar el tamaño.
fn border(at: POINT, client: RECT, edge: i32) -> Option<u32> {
    // Las esquinas son más generosas: cuesta acertarles.
    let near = |edge: i32| (at.x < edge, at.x >= client.right - edge, at.y < edge, at.y >= client.bottom - edge);
    let (left, right, top, bottom) = near(edge);
    if !(left || right || top || bottom) {
        return None;
    }
    let wide = near(edge * 2);
    Some(match (wide.0, wide.1, wide.2, wide.3) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        _ if left => HTLEFT,
        _ if right => HTRIGHT,
        _ if top => HTTOP,
        _ => HTBOTTOM,
    })
}

/// Hace lo que pide un botón de la ventana. Fuera de `with`: manda mensajes.
fn command(window: HWND) {
    let Some(Some(what)) = with(|win| win.app.window.take()) else { return };
    if what == 1 && whole() {
        with(|win| win.app.full = false);
        return;
    }
    // SAFETY: ventana propia, en su hilo.
    unsafe {
        let _ = match what {
            0 => ShowWindow(window, SW_MINIMIZE),
            1 => ShowWindow(window, if IsZoomed(window).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }),
            _ => {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
        };
    }
}

/// Esconde la ventana junto al reloj, o la vuelve a mostrar.
fn hide(window: HWND, on: bool) {
    let bar = with(|win| {
        win.app.tray = on;
        win.app.touched = Instant::now();
        win.app.wake();
        win.dirty = true;
        win.app.game.on
    });
    // SAFETY: ventana propia, en su hilo y fuera de `with`.
    unsafe {
        if on {
            let _ = ShowWindow(window, SW_HIDE);
        } else if bar == Some(false) {
            let _ = ShowWindow(window, if IsIconic(window).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(window);
        }
    }
}

/// El menú del ícono junto al reloj.
fn menu(window: HWND) {
    let Some((seen, playing, some)) = with(|win| (!win.app.tray, win.app.now.playing, win.app.now.item.is_some())) else {
        return;
    };
    let off = if some { MF_STRING } else { MF_STRING | MF_GRAYED };
    // SAFETY: menú propio, que se destruye al final.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(if seen { tr("Ocultar") } else { tr("Abrir Fluify") }));
        let _ = AppendMenuW(menu, off, 2, &HSTRING::from(if playing { tr("Pausar") } else { tr("Reproducir") }));
        let _ = AppendMenuW(menu, off, 3, &HSTRING::from(tr("Siguiente")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 4, &HSTRING::from(tr("Salir")));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Sin esto el menú no se cierra al hacer clic afuera.
        let _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, window, None);
        let _ = DestroyMenu(menu);
        chosen.0
    };
    match chosen {
        1 => hide(window, seen),
        2 => _ = with(|win| win.app.toggle()),
        3 => _ = with(|win| win.app.skip(true)),
        // SAFETY: ventana propia.
        4 => _ = unsafe { DestroyWindow(window) },
        _ => {}
    }
    wake();
}

/// Pone o saca el ícono junto al reloj. Está mientras Fluify arranque con Windows, o si está escondido.
fn icon(window: HWND, on: bool) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    for (to, from) in data.szTip.iter_mut().zip("Fluify".encode_utf16()) {
        *to = from;
    }
    // SAFETY: estructura completa; el ícono sale del propio programa.
    unsafe {
        if let Ok(module) = GetModuleHandleW(None) {
            data.hIcon = LoadIconW(Some(module.into()), PCWSTR(1 as _)).unwrap_or_default();
        }
        Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &data).as_bool()
    }
}

/// Entra o sale de la pantalla completa. También va fuera de `with`. El mini reproductor y el
/// modo juego salen de ella, y al terminar se vuelve.
fn fill_screen(window: HWND) {
    let on = with(|win| win.app.full && !win.app.mini && !win.app.game.on);
    // SAFETY: ventana propia, estructuras completas, en el hilo que la creó.
    unsafe {
        if on.is_none_or(|on| on == whole()) || IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() {
            return;
        }
        if on == Some(true) {
            let mut framed = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(window, &mut framed);
            with(|win| win.framed = Some(framed));
            let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen);
            let r = screen.rcMonitor;
            WHOLE.store(true, Ordering::Relaxed);
            SetWindowLongPtrW(window, GWL_STYLE, (WS_POPUP | WS_VISIBLE | WS_MINIMIZEBOX).0 as isize);
            corners(window, DWMWCP_DONOTROUND);
            let _ = SetWindowPos(window, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        } else {
            WHOLE.store(false, Ordering::Relaxed);
            SetWindowLongPtrW(window, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE).0 as isize);
            corners(window, DWMWCP_DEFAULT);
            if let Some(framed) = with(|win| win.framed.take()).flatten() {
                let _ = SetWindowPlacement(window, &framed);
            }
            let _ = SetWindowPos(window, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
    }
    with(|win| win.dirty = true);
}

/// Pasa entre la ventana, el mini reproductor y la barra del modo juego. Va fuera de
/// `with`: cada cambio de tamaño manda mensajes que necesitan usar la ventana.
fn switch(window: HWND) {
    let Some((goal, hidden, was_hidden, zoom, tray)) = with(|win| {
        let game = &win.app.game;
        let goal = if game.on { BAR } else if win.app.mini { MINI } else { FULL };
        let hidden = game.hidden && game.on;
        (goal, hidden, std::mem::replace(&mut win.hidden, hidden), win.zoom, win.app.tray)
    }) else {
        return;
    };
    let from = shape();
    // SAFETY: ventana propia, estructuras completas, en el hilo que la creó.
    unsafe {
        if goal == from {
            if hidden == was_hidden || goal != BAR {
                return;
            }
            let _ = ShowWindow(window, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
            with(|win| win.dirty = true);
            return;
        }
        if from == FULL {
            let mut before = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(window, &mut before);
            with(|win| win.before = Some(before));
        } else {
            let mut now = RECT::default();
            let _ = GetWindowRect(window, &mut now);
            with(|win| win.spots[usize::from(from) - 1] = Some((now.left, now.top)));
        }
        if from == BAR {
            juego::shortcuts(window, false);
        }
        if goal == FULL {
            let before = with(|win| win.before.take());
            SHAPE.store(FULL, Ordering::Relaxed);
            SetWindowLongPtrW(window, GWL_EXSTYLE, 0);
            SetWindowLongPtrW(window, GWL_STYLE, WS_OVERLAPPEDWINDOW.0 as isize);
            corners(window, DWMWCP_DEFAULT);
            let _ = SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            if let Some(mut before) = before.flatten() {
                // Si estaba minimizada vuelve minimizada, sin robar el foco.
                if before.showCmd == SW_SHOWMINIMIZED.0 as u32 {
                    before.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
                }
                if tray {
                    before.showCmd = SW_HIDE.0 as u32;
                }
                let _ = SetWindowPlacement(window, &before);
            }
            let _ = ShowWindow(window, if tray { SW_HIDE } else { SW_SHOWNA });
        } else {
            let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen);
            let px = |v: f32| (v * zoom) as i32;
            let (size, corner) = if goal == BAR {
                let size = (px(juego::WIDE), px(juego::TALL));
                (size, (screen.rcMonitor.right - size.0 - px(20.), screen.rcMonitor.top + px(20.)))
            } else {
                // Abajo a la derecha, arriba de la barra de tareas.
                let size = (px(mini::WIDE), px(mini::TALL));
                (size, (screen.rcWork.right - size.0 - px(20.), screen.rcWork.bottom - size.1 - px(20.)))
            };
            let (x, y) = with(|win| win.spots[usize::from(goal) - 1]).flatten().unwrap_or(corner);
            SHAPE.store(goal, Ordering::Relaxed);
            if IsIconic(window).as_bool() || IsZoomed(window).as_bool() {
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            }
            // La barra nunca toma el foco: tocarla no saca al juego de adelante.
            let quiet = if goal == BAR { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) };
            let show = goal == BAR || !tray;
            SetWindowLongPtrW(window, GWL_STYLE, if show { WS_POPUP | WS_VISIBLE } else { WS_POPUP }.0 as isize);
            SetWindowLongPtrW(window, GWL_EXSTYLE, (quiet | WS_EX_TOPMOST | WS_EX_APPWINDOW).0 as isize);
            corners(window, DWMWCP_ROUND);
            let show = if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            // Si ya estaba siempre visible, hay que soltarla para que vuelva a quedar adelante.
            let _ = SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, size.0, size.1, SWP_NOACTIVATE | SWP_FRAMECHANGED | show);
            if goal == BAR {
                juego::shortcuts(window, true);
                with(|win| win.gpu.rest());
            }
        }
    }
    with(|win| win.dirty = true);
}

fn corners(window: HWND, kind: DWM_WINDOW_CORNER_PREFERENCE) {
    // SAFETY: el valor vive toda la llamada. Windows 10 lo ignora.
    unsafe {
        let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const kind).cast(), 4);
    }
}

/// `quiet`: empieza escondido junto al reloj.
pub fn run(quiet: bool) -> Result<()> {
    // SAFETY: creación normal de una ventana y su bucle de mensajes, todo en este hilo.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = HSTRING::from(sys::CLASS);
        RegisterClassW(&WNDCLASSW {
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default(),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            lpfnWndProc: Some(handle),
            ..Default::default()
        });
        let zoom = GetDpiForSystem() as f32 / 96.;
        let mut desk = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut desk).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
        let fit = |wanted: f32, room: i32| ((wanted * zoom) as i32).min(room);
        let (w, h) = (fit(1440., desk.right - desk.left), fit(900., desk.bottom - desk.top));
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            &class,
            w!("Fluify"),
            WS_OVERLAPPEDWINDOW,
            desk.left + (desk.right - desk.left - w) / 2,
            desk.top + (desk.bottom - desk.top - h) / 2,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        WINDOW.store(window.0 as isize, Ordering::Relaxed);
        // Conserva la sombra que Windows le pone a las ventanas.
        let _ = DwmExtendFrameIntoClientArea(window, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let _ = SetWindowPos(window, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        let inbox = app::mailbox(wake);
        let gpu = Gpu::new(window)?;
        let loader = Loader::new(crate::covers::folder(), |loaded| {
            app::post(move |app| app.covers.push(loaded));
        });
        let mut win = Win {
            window,
            gpu,
            ui: Ui::new(loader),
            app: App::new(),
            last: Instant::now(),
            dirty: true,
            reveal: None,
            high: None,
            tracking: false,
            marking: None,
            taps: (0, Instant::now(), (0., 0.)),
            zoom: GetDpiForWindow(window) as f32 / 96.,
            before: None,
            framed: None,
            spots: [None; 2],
            hidden: false,
            icon: false,
            anchor: None,
        };
        win.app.tray = quiet;
        if quiet {
            win.app.intro = None;
        }
        if std::env::args().any(|a| a == crate::instalador::UPDATED) && win.app.changes.is_none() {
            win.app.say(&tf!("Fluify se actualizó a la {}", crate::actualizar::CURRENT));
        }
        TASKBAR.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let mut client = RECT::default();
        GetClientRect(window, &mut client)?;
        win.resize(client.right as u32, client.bottom as u32)?;
        win.dress();
        win.frame();
        WIN.set(Some(win));
        if !quiet {
            let _ = ShowWindow(window, SW_SHOW);
        }
        sys::media_keys(crate::panel::press);
        let panel = crate::panel::Panel::new(window);

        let mut message = MSG::default();
        let mut beat = Instant::now();
        'all: loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    break 'all;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            command(window);
            if with(|win| win.app.quit) == Some(true) {
                let _ = DestroyWindow(window);
                continue;
            }
            fill_screen(window);
            switch(window);
            let hidden = IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool();
            let wait = with(|win| {
                for f in inbox.try_iter() {
                    f(&mut win.app);
                    win.dirty = true;
                }
                let wait = win.app.tick();
                // El año nuevo se festeja apenas se vea la ventana.
                win.dirty |= win.app.toast_due();
                panel.show(&win.app.now);
                let icon_on = win.app.startup || win.app.tray;
                if icon_on != win.icon && icon(window, icon_on) {
                    win.icon = icon_on;
                }
                if hidden {
                    medidor::follow(0, false);
                    return Duration::from_millis(500);
                }
                // Lo que se mueve por adorno alcanza con veinte cuadros por segundo.
                let slow = Duration::from_millis(if win.ui.calm && win.ui.idle && !win.app.game.on { 250 } else if win.ui.quick { 33 } else if win.ui.idle { 50 } else if win.app.game.on { 1000 } else { 500 });
                let playing = win.app.now.playing || win.app.ambient.is_some();
                if win.dirty || win.ui.moving || ((win.ui.idle || playing) && beat.elapsed() >= slow) {
                    beat = Instant::now();
                    win.frame();
                }
                if win.ui.moving || win.dirty {
                    Duration::ZERO
                } else if win.ui.idle || playing {
                    wait.min(slow)
                } else {
                    wait
                }
            });
            let wait = wait.unwrap_or(Duration::from_millis(20));
            if !wait.is_zero() {
                MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        if let Some(win) = WIN.take() {
            if win.icon {
                icon(window, false);
            }
            win.app.close();
        }
    }
    Ok(())
}
