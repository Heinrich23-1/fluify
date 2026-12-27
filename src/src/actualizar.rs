//! Versiones nuevas de Fluify, que se publican en GitHub Releases.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::Agent;

/// Repositorio donde se publican. Quien haga su propia versión tiene que cambiarlo.
const REPOSITORY: &str = "Heinrich23-1/fluify";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// Cómo termina el archivo de cada sistema.
const ASSET: &str = if cfg!(windows) { "-instalador.exe" } else { ".appimage" };
/// Un instalador más grande que esto no es de Fluify.
const LIMIT: u64 = 80 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    /// SHA-256 que publica GitHub, en hexadecimal.
    digest: String,
}

fn server() -> String {
    #[cfg(feature = "simulado")]
    if let Ok(url) = std::env::var("FLUIFY_GITHUB") {
        return url;
    }
    "https://api.github.com".to_owned()
}

fn agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .user_agent("Fluify")
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into()
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next().unwrap_or(Some(0))?];
    parts.next().is_none().then_some(all)
}

pub fn newer(version: &str, than: &str) -> bool {
    matches!((numbers(version), numbers(than)), (Some(a), Some(b)) if a > b)
}

/// Lee la respuesta de GitHub. `None` si no hay nada más nuevo que `current`.
fn read(v: &Value, current: &str) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches(['v', 'V']);
    if v["draft"] == true || v["prerelease"] == true || !newer(version, current) {
        return None;
    }
    let ends = |a: &&Value| a["name"].as_str().is_some_and(|n| n.to_lowercase().ends_with(ASSET));
    let asset = v["assets"].as_array()?.iter().find(ends)?;
    let url = asset["browser_download_url"].as_str()?;
    let ours = format!("https://github.com/{REPOSITORY}/releases/download/").to_lowercase();
    // Sin una huella con la que comparar no se instala nada.
    let digest = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let whole = digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
    (whole && (url.to_lowercase().starts_with(&ours) || cfg!(feature = "simulado")))
        .then(|| Release { version: version.to_owned(), url: url.to_owned(), digest })
}

/// La versión publicada, si es más nueva que esta. `Err` si no se pudo preguntar.
pub fn check() -> Result<Option<Release>, ()> {
    let url = format!("{}/repos/{REPOSITORY}/releases/latest", server());
    let mut reply = agent().get(url).header("Accept", "application/vnd.github+json").call().map_err(drop)?;
    match reply.status().as_u16() {
        200 => {}
        // Todavía no se publicó ninguna.
        404 => return Ok(None),
        _ => return Err(()),
    }
    let text = reply.body_mut().read_to_string().map_err(drop)?;
    Ok(read(&serde_json::from_str(&text).map_err(drop)?, CURRENT))
}

/// Página del proyecto.
pub fn page() -> String {
    format!("https://github.com/{REPOSITORY}")
}

pub fn folder() -> PathBuf {
    crate::store::bulky_dir().join("actualizacion")
}

/// Baja el instalador y comprueba que llegó entero.
pub fn download(release: &Release) -> Option<PathBuf> {
    let path = folder().join(format!("Fluify-{}{ASSET}", release.version));
    if std::fs::read(&path).is_ok_and(|b| matches(&b, &release.digest)) {
        return Some(path);
    }
    let mut reply = agent().get(&release.url).call().ok()?;
    if reply.status() != 200 {
        return None;
    }
    let bytes = reply.body_mut().with_config().limit(LIMIT).read_to_vec().ok()?;
    if !matches(&bytes, &release.digest) {
        return None;
    }
    std::fs::create_dir_all(folder()).ok()?;
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

fn matches(bytes: &[u8], digest: &str) -> bool {
    let sum: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    sum == digest
}

/// Sigue siendo el mismo archivo que se bajó: pudo pasar un rato desde entonces.
pub fn intact(path: &Path, release: &Release) -> bool {
    std::fs::read(path).is_ok_and(|b| matches(&b, &release.digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn solo_ofrece_versiones_mas_nuevas() {
        assert!(newer("v0.10.0", "0.9.3") && newer("1.0", "0.9.3"));
        assert!(!newer("0.4.0", "0.4.0") && !newer("0.3.9", "0.4.0") && !newer("beta", "0.4.0") && !newer("0.5.0.1", "0.4.0"));
        let digest = "Ab".repeat(32);
        let release = |tag: &str, name: &str, digest: &str| {
            json!({"tag_name": tag, "assets": [
                {"name": "Fluify-windows.zip", "browser_download_url": "https://github.com/x.zip"},
                {"name": name, "digest": digest,
                 "browser_download_url": format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}")},
            ]})
        };
        let good = format!("sha256:{digest}");
        let file = |version: &str| format!("Fluify-{version}{ASSET}");
        let found = read(&release("v0.5.0", &file("0.5.0"), &good), "0.4.0").unwrap();
        assert_eq!((found.version.as_str(), found.digest), ("0.5.0", digest.to_lowercase()));
        assert_eq!(read(&release("v0.4.0", &file("0.4.0"), &good), "0.4.0"), None);
        assert_eq!(read(&release("v0.5.0", "otra-cosa.zip", &good), "0.4.0"), None);
        assert_eq!(read(&release("v0.5.0", &file("0.5.0"), "sha256:12"), "0.4.0"), None);
        let mut early = release("v0.5.0", &file("0.5.0"), &good);
        early["prerelease"] = json!(true);
        assert_eq!(read(&early, "0.4.0"), None);
    }

    #[test]
    fn compara_la_huella() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(matches(b"", empty) && !matches(b"x", empty));
    }
}
