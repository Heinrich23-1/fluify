//! Lo que se guarda en disco. Las claves van cifradas con la cuenta de Windows.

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
    /// No pasar solo al modo juego.
    pub game_off: bool,
    /// Diferencia con la transparencia y el tamaño normales, en puntos.
    pub glass: i32,
    pub size: i32,
    pub ambient_off: bool,
    pub waves_off: bool,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("Fluify")
}

fn file() -> PathBuf {
    data_dir().join("cuenta.dat")
}

impl Account {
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
        Some(Self {
            client_id: text("client_id"),
            refresh_token: text("refresh_token"),
            soloist_key: text("soloist_key"),
            volume: v["volume"].as_u64().map(|n| n.min(100) as u8),
            theme: v["theme"].as_u64().unwrap_or(0) as usize,
            layout: v["layout"].as_u64().unwrap_or(0) as usize,
            game_off: v["game_off"].as_bool().unwrap_or(false),
            glass: v["glass"].as_i64().unwrap_or(0).clamp(-50, 50) as i32,
            size: v["size"].as_i64().unwrap_or(0).clamp(-20, 40) as i32,
            ambient_off: v["ambient_off"].as_bool().unwrap_or(false),
            waves_off: v["waves_off"].as_bool().unwrap_or(false),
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
            "game_off": self.game_off,
            "glass": self.glass,
            "size": self.size,
            "ambient_off": self.ambient_off,
            "waves_off": self.waves_off,
        })
        .to_string()
        .into_bytes()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let sealed = crate::sys::protect(&self.encode())
            .ok_or_else(|| std::io::Error::other("Windows no pudo cifrar los datos"))?;
        write(&file(), &sealed)
    }
}

/// Escribe aparte y renombra: un corte a mitad no puede dejar el archivo a medias.
pub fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(data_dir())?;
    let temporary = file.with_extension("nuevo");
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
            game_off: true,
            glass: -20,
            size: 15,
            ambient_off: true,
            waves_off: false,
        };
        assert_eq!(Account::parse(&a.encode()), Some(a));
        assert_eq!(Account::parse(b"basura"), None);
    }
}
