//! Los atajos del modo juego en Linux, y lo que la barra necesita para verse sobre el juego sin
//! sacarlo de adelante. En KDE los atajos los maneja el escritorio, y se cambian en sus
//! preferencias. En los demás se le piden a X11.

use crate::app::post;
use crate::idioma::tr;
use crate::juego::shortcut;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, GrabMode, MapState, ModMask, PropMode, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use zbus::blocking::{Connection, MessageIterator};

/// Con Ctrl y Alt, en el orden que espera `shortcut`: nombre, tecla para KDE y tecla para X11.
const KEYS: [(&str, i32, u32); 6] = [
    ("tocar", 0x20, 0x20),
    ("siguiente", 0x0100_0014, 0xff53),
    ("anterior", 0x0100_0012, 0xff51),
    ("subir", 0x0100_0013, 0xff52),
    ("bajar", 0x0100_0015, 0xff54),
    ("barra", 0x46, 0x66),
];

/// Cómo se llaman en las preferencias de KDE.
fn names() -> [&'static str; 6] {
    [tr("Reproducir o pausar"), tr("Siguiente"), tr("Anterior"), tr("Subir el volumen"), tr("Bajar el volumen"), tr("Mostrar u ocultar la barra")]
}
const CTRL_ALT: i32 = 0x0400_0000 | 0x0800_0000;

static ON: AtomicBool = AtomicBool::new(false);

/// Los atajos existen solo en modo juego, para no quitárselos a otros programas.
pub fn shortcuts(on: bool) {
    static DESKTOP: OnceLock<Option<Connection>> = OnceLock::new();
    if ON.swap(on, Ordering::Relaxed) == on {
        return;
    }
    if let Some(bus) = DESKTOP.get_or_init(kde)
        && ask_kde(bus, on).is_ok()
    {
        return;
    }
    if let Some(x) = x11() {
        let _ = grab(x, on);
    }
}

fn press(index: usize) {
    if ON.load(Ordering::Relaxed) {
        post(move |app| shortcut(app, index));
    }
}

// ---------- KDE ----------

const PLACE: (&str, &str) = ("org.kde.kglobalaccel", "/kglobalaccel");

/// Se queda esperando las teclas, si el escritorio es KDE.
fn kde() -> Option<Connection> {
    let bus = Connection::session().ok()?;
    let there: bool = zbus::blocking::fdo::DBusProxy::new(&bus).ok()?.name_has_owner(PLACE.0.try_into().ok()?).ok()?;
    if !there {
        return None;
    }
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.kde.kglobalaccel.Component")
        .ok()?
        .path("/component/fluify")
        .ok()?
        .build();
    let calls = MessageIterator::for_match_rule(rule, &bus, None).ok()?;
    thread::spawn(move || {
        for call in calls.flatten() {
            let head = call.header();
            let again = match head.member().map(|m| m.as_str()) {
                Some("globalShortcutPressed") => false,
                Some("globalShortcutRepeated") => true,
                _ => continue,
            };
            let Ok((_, name, _)) = call.body().deserialize::<(String, String, i64)>() else { continue };
            // Solo el volumen se puede dejar apretado.
            if let Some(i) = KEYS.iter().position(|k| k.0 == name).filter(|i| !again || is_volume(*i)) {
                press(i);
            }
        }
    });
    Some(bus)
}

fn is_volume(index: usize) -> bool {
    matches!(index, 3 | 4)
}

fn ask_kde(bus: &Connection, on: bool) -> zbus::Result<()> {
    for ((name, key, _), title) in KEYS.into_iter().zip(names()) {
        let action = ["fluify", name, "Fluify", title];
        if !on {
            bus.call_method(Some(PLACE.0), PLACE.1, Some("org.kde.KGlobalAccel"), "setInactive", &(action.as_slice(),))?;
            continue;
        }
        bus.call_method(Some(PLACE.0), PLACE.1, Some("org.kde.KGlobalAccel"), "doRegister", &(action.as_slice(),))?;
        let combo = [CTRL_ALT | key, 0, 0, 0];
        let keys = [(combo.as_slice(),)];
        // Primero la de fábrica, y después la que vale: si se cambió en las preferencias, KDE deja esa.
        for flags in [8u32, 2] {
            bus.call_method(Some(PLACE.0), PLACE.1, Some("org.kde.KGlobalAccel"), "setShortcutKeys", &(action.as_slice(), keys.as_slice(), flags))?;
        }
    }
    Ok(())
}

// ---------- X11 ----------

struct X11 {
    link: RustConnection,
    root: Window,
    /// Qué tecla del teclado hace cada atajo.
    keys: [Option<u8>; 6],
}

fn x11() -> Option<&'static X11> {
    static X: OnceLock<Option<X11>> = OnceLock::new();
    X.get_or_init(|| {
        let (link, screen) = x11rb::connect(None).ok()?;
        let setup = link.setup();
        let root = setup.roots[screen].root;
        let (low, high) = (setup.min_keycode, setup.max_keycode);
        let map = link.get_keyboard_mapping(low, high - low + 1).ok()?.reply().ok()?;
        let each = usize::from(map.keysyms_per_keycode).max(1);
        let keys = KEYS.map(|(_, _, sign)| map.keysyms.chunks(each).position(|k| k.contains(&sign)).map(|n| low + n as u8));
        Some(X11 { link, root, keys })
    })
    .as_ref()
}

fn grab(x: &'static X11, on: bool) -> Result<(), Box<dyn std::error::Error>> {
    static LISTEN: std::sync::Once = std::sync::Once::new();
    if on {
        LISTEN.call_once(|| {
            thread::spawn(|| listen(x));
        });
    }
    for key in x.keys.into_iter().flatten() {
        // Con y sin Bloq Mayús y Bloq Num.
        for locks in [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            let with = ModMask::CONTROL | ModMask::M1 | locks;
            // Si otro programa ya usa el atajo, queda para él.
            if on {
                x.link.grab_key(false, x.root, with, key, GrabMode::ASYNC, GrabMode::ASYNC)?.ignore_error();
            } else {
                x.link.ungrab_key(key, x.root, with)?.ignore_error();
            }
        }
    }
    x.link.flush()?;
    Ok(())
}

fn listen(x: &X11) {
    // Al dejar una tecla apretada, X11 la suelta y la aprieta en el mismo instante.
    let mut left: HashMap<u8, u32> = HashMap::new();
    while let Ok(event) = x.link.wait_for_event() {
        match event {
            Event::KeyRelease(key) => {
                left.insert(key.detail, key.time);
            }
            Event::KeyPress(key) => {
                let again = left.get(&key.detail) == Some(&key.time);
                if let Some(i) = x.keys.iter().position(|k| *k == Some(key.detail)).filter(|i| !again || is_volume(*i)) {
                    press(i);
                }
            }
            _ => {}
        }
    }
}

/// Con la ventana escondida: la saca del cuidado del escritorio, como un menú, o se la devuelve.
/// Así se ve sobre la pantalla completa y tocarla no saca al juego de adelante. En Wayland no se puede.
pub fn float(window: Window, on: bool) {
    let change = |x: &X11| -> Result<(), Box<dyn std::error::Error>> {
        let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> { Ok(x.link.intern_atom(false, name.as_bytes())?.reply()?.atom) };
        // El escritorio suelta la ventana un momento después de esconderla y, al soltarla, la devuelve a
        // su lugar. Si se mostrara antes, la barra quedaría ahí y debajo del juego.
        for _ in 0..50 {
            let free = x.link.query_tree(window)?.reply()?.parent == x.root;
            if free && x.link.get_window_attributes(window)?.reply()?.map_state == MapState::UNMAPPED {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let kind = atom(if on { "_NET_WM_WINDOW_TYPE_NOTIFICATION" } else { "_NET_WM_WINDOW_TYPE_NORMAL" })?;
        x.link.change_property32(PropMode::REPLACE, window, atom("_NET_WM_WINDOW_TYPE")?, AtomEnum::ATOM, &[kind])?.check()?;
        x.link.change_window_attributes(window, &ChangeWindowAttributesAux::new().override_redirect(u32::from(on)))?.check()?;
        Ok(())
    };
    if let Some(x) = x11() {
        let _ = change(x);
    }
}

/// Dónde está el mouse en la pantalla: el escritorio no arrastra la barra, así que se mueve sola.
pub fn mouse() -> Option<(i32, i32)> {
    let x = x11()?;
    let at = x.link.query_pointer(x.root).ok()?.reply().ok()?;
    Some((at.root_x.into(), at.root_y.into()))
}
