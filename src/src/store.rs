//! Lo que se guarda en disco. En Windows las claves van cifradas con la
//! cuenta del sistema; en Linux, el archivo solo lo puede leer quien usa Fluify.

use crate::idioma::tr;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Account {
    pub client_id: String,
    pub refresh_token: String,
    pub soloist_key: String,
    pub volume: Option<u8>,
    /// Tema elegido, por posición.
    pub theme: usize,
    /// Distribución elegida: Riel, Bloques o Escenario.
    pub layout: usize,
    /// Barra lateral de Riel: 0 se abre sola, 1 queda abierta, 2 queda angosta.
    pub rail: u8,
    /// No pasar solo al modo juego.
    pub game_off: bool,
    /// Diferencia con la transparencia y el tamaño normales, en puntos.
    pub glass: i32,
    pub size: i32,
    pub ambient_off: bool,
    /// No anotar lo que se escucha.
    pub diary_off: bool,
    pub waves_off: bool,
    /// Sin los adornos de Navidad, y sin los de Año Nuevo.
    pub xmas_off: bool,
    pub new_year_off: bool,
    /// El último año nuevo que se festejó.
    pub greeted: i32,
    /// La última Navidad que se festejó, por el año que le sigue.
    pub caroled: i32,
    /// En la portada grande se ve la letra en vez de la fila.
    pub words: bool,
    /// Sin letras: no se le pide nada a LRCLIB.
    pub words_off: bool,
    /// Sin el sonido del comienzo.
    pub chime_off: bool,
    /// No buscar versiones nuevas de Fluify.
    pub update_off: bool,
    /// Última versión que se intentó instalar sola: no se insiste.
    pub tried: String,
    /// Última versión de la que se vieron los cambios.
    pub seen: String,
    /// Idioma elegido. Vacío: el de Windows.
    pub language: String,
    /// Transición entre canciones: 0 corta, 1 larga, 2 ninguna.
    pub fade: u8,
    pub fade_off: bool,
    /// Lo último que se buscó, de lo más nuevo a lo más viejo.
    pub searched: Vec<String>,
    /// Listas fijadas arriba, y el orden de las demás.
    pub pins: Vec<String>,
    pub order: Vec<String>,
    /// Orden de las listas: 0 a mano, 1 por nombre, 2 por lo último que se escuchó.
    pub sorting: u8,
    /// Listas y álbumes que sonaron, y cuándo.
    pub played: Vec<(String, i64)>,
    /// Mostrar cuánto falta en vez de cuánto dura.
    pub remain: bool,
    /// Menos animaciones y menos cuadros por segundo.
    pub calm: bool,
    /// El ecualizador, y cuántos decibeles lleva cada banda.
    pub eq: bool,
    pub bands: [i8; 6],
    /// Ancho del título y de la fecha en las listas, en diezmilésimos del lugar. Cero, el de siempre.
    pub widths: [u16; 2],
    /// Playlists de otras personas donde esta cuenta también agrega canciones.
    pub joint: Vec<String>,
}

/// Lo más que sube o baja una banda, en decibeles.
pub const BAND: i8 = 12;

pub fn data_dir() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) { set("LOCALAPPDATA") } else { set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local/share"))) };
    let base = base.unwrap_or_else(std::env::temp_dir);
    base.join("Fluify")
}

/// Dónde van las portadas y las actualizaciones, que son lo que más ocupa.
pub fn bulky_dir() -> PathBuf {
    crate::instalador::bulky()
}

fn file() -> PathBuf {
    data_dir().join("cuenta.dat")
}

impl Account {
    /// Segundos de crossfade, si está puesto.
    pub fn fading(&self) -> Option<f32> {
        (!self.fade_off).then_some(f32::from(self.fade))
    }

    pub fn load() -> Self {
        fs::read(file())
            .ok()
            .and_then(|bytes| crate::sys::unprotect(&bytes))
            .and_then(|plain| Self::parse(&plain))
            .unwrap_or_default()
    }

    fn parse(plain: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(plain).ok()?;
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
        let list = |key: &str| v[key].as_array().into_iter().flatten().filter_map(|u| u.as_str().map(str::to_owned)).collect();
        Some(Self {
            client_id: text("client_id"),
            refresh_token: text("refresh_token"),
            soloist_key: text("soloist_key"),
            volume: v["volume"].as_u64().map(|n| n.min(100) as u8),
            theme: v["theme"].as_u64().unwrap_or(0) as usize,
            layout: v["layout"].as_u64().unwrap_or(0) as usize,
            rail: v["rail"].as_u64().unwrap_or(0).min(2) as u8,
            game_off: v["game_off"].as_bool().unwrap_or(false),
            glass: v["glass"].as_i64().unwrap_or(0).clamp(-50, 50) as i32,
            size: v["size"].as_i64().unwrap_or(0).clamp(-20, 40) as i32,
            ambient_off: v["ambient_off"].as_bool().unwrap_or(false),
            diary_off: v["diary_off"].as_bool().unwrap_or(false),
            waves_off: v["waves_off"].as_bool().unwrap_or(false),
            xmas_off: v["xmas_off"].as_bool().unwrap_or(false),
            new_year_off: v["new_year_off"].as_bool().unwrap_or(false),
            greeted: v["greeted"].as_i64().unwrap_or(0) as i32,
            caroled: v["caroled"].as_i64().unwrap_or(0) as i32,
            words: v["words"].as_bool().unwrap_or(false),
            words_off: v["words_off"].as_bool().unwrap_or(false),
            chime_off: v["chime_off"].as_bool().unwrap_or(false),
            update_off: v["update_off"].as_bool().unwrap_or(false),
            tried: text("tried"),
            seen: text("seen"),
            language: text("language"),
            fade: v["fade"].as_u64().unwrap_or(5).clamp(1, 12) as u8,
            // Hasta la 0.6.0 de prueba se guardaba "blend", con 2 como ninguna.
            fade_off: v["fade_off"].as_bool().unwrap_or(v["blend"] == 2),
            searched: list("searched"),
            pins: list("pins"),
            order: list("order"),
            joint: list("joint"),
            sorting: v["sorting"].as_u64().unwrap_or(0).min(2) as u8,
            played: v["played"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.to_owned(), p[1].as_i64()?))).collect(),
            remain: v["remain"].as_bool().unwrap_or(false),
            calm: v["calm"].as_bool().unwrap_or(false),
            eq: v["eq"].as_bool().unwrap_or(false),
            bands: std::array::from_fn(|i| v["bands"][i].as_i64().unwrap_or(0).clamp(-i64::from(BAND), i64::from(BAND)) as i8),
            widths: std::array::from_fn(|i| v["widths"][i].as_u64().unwrap_or(0).min(10_000) as u16),
        })
    }

    fn encode(&self) -> Vec<u8> {
        json!({
            "client_id": self.client_id,
            "refresh_token": self.refresh_token,
            "soloist_key": self.soloist_key,
            "volume": self.volume,
            "theme": self.theme,
            "layout": self.layout,
            "rail": self.rail,
            "game_off": self.game_off,
            "glass": self.glass,
            "size": self.size,
            "ambient_off": self.ambient_off,
            "diary_off": self.diary_off,
            "waves_off": self.waves_off,
            "xmas_off": self.xmas_off,
            "new_year_off": self.new_year_off,
            "greeted": self.greeted,
            "caroled": self.caroled,
            "words": self.words,
            "words_off": self.words_off,
            "chime_off": self.chime_off,
            "update_off": self.update_off,
            "tried": self.tried,
            "seen": self.seen,
            "language": self.language,
            "fade": self.fade,
            "fade_off": self.fade_off,
            "searched": self.searched,
            "pins": self.pins,
            "order": self.order,
            "sorting": self.sorting,
            "played": self.played,
            "remain": self.remain,
            "calm": self.calm,
            "eq": self.eq,
            "bands": self.bands,
            "widths": self.widths,
            "joint": self.joint,
        })
        .to_string()
        .into_bytes()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let sealed = crate::sys::protect(&self.encode())
            .ok_or_else(|| std::io::Error::other(tr("Windows no pudo cifrar los datos")))?;
        write(&file(), &sealed)
    }
}

/// Escribe aparte y renombra: un corte a mitad no puede dejar el archivo a medias.
pub fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(data_dir())?;
    let temporary = file.with_extension("nuevo");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        // Solo este usuario puede leerlo.
        let _ = fs::remove_file(&temporary);
        fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary)?.write_all(bytes)?;
    }
    #[cfg(not(unix))]
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_cuenta_sobrevive_ida_y_vuelta() {
        let a = Account {
            client_id: "abc".into(),
            refresh_token: "r\"1".into(),
            soloist_key: "k".into(),
            volume: Some(40),
            theme: 2,
            layout: 1,
            rail: 2,
            game_off: true,
            glass: -20,
            size: 15,
            ambient_off: true,
            diary_off: true,
            waves_off: false,
            xmas_off: true,
            new_year_off: true,
            greeted: 2027,
            caroled: 2026,
            words: true,
            words_off: true,
            chime_off: false,
            update_off: true,
            tried: "0.5.0".into(),
            seen: "0.4.0".into(),
            language: "pt".into(),
            fade: 7,
            fade_off: true,
            searched: vec!["ana".into()],
            pins: vec!["b".into()],
            order: vec!["b".into(), "a".into()],
            sorting: 2,
            played: vec![("a".into(), 5)],
            remain: true,
            calm: true,
            eq: true,
            bands: [-12, 0, 3, 0, 0, 12],
            widths: [4200, 1500],
            joint: vec!["c".into()],
        };
        assert_eq!(Account::parse(&a.encode()), Some(a));
        assert_eq!(Account::parse(b"basura"), None);
    }
}
