//! Inicio de sesión en la página de Spotify (OAuth con PKCE). La contraseña se
//! escribe en el navegador; aquí solo llega un código de un solo uso.

use crate::idioma::tr;
use crate::tf;
use crate::api::{self, Error, Tokens};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const REDIRECT: &str = "http://127.0.0.1:8989/login";
const SCOPES: &str = "user-library-read user-library-modify playlist-read-private \
    playlist-read-collaborative user-read-recently-played user-read-playback-state \
    user-modify-playback-state user-top-read playlist-modify-public playlist-modify-private \
    user-follow-read user-follow-modify ugc-image-upload";
const PATIENCE: Duration = Duration::from_secs(300);

/// Cada intento nuevo cancela el anterior, que estaría ocupando el puerto.
static ATTEMPT: AtomicU64 = AtomicU64::new(0);

/// `None` si otro intento más nuevo lo reemplazó.
pub fn run(client_id: &str) -> Option<Result<Tokens, Error>> {
    let mine = ATTEMPT.fetch_add(1, Ordering::SeqCst) + 1;
    let result = attempt(client_id, mine);
    (ATTEMPT.load(Ordering::SeqCst) == mine).then_some(result)
}

fn attempt(client_id: &str, mine: u64) -> Result<Tokens, Error> {
    let listener = bind(mine)?;
    let (verifier, state) = (random(), random());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    crate::sys::open(&format!(
        "{}/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&state={state}\
         &code_challenge_method=S256&code_challenge={challenge}",
        api::accounts_url(),
        api::encode(client_id),
        api::encode(SCOPES),
        api::encode(REDIRECT),
    ));
    let code = wait(&listener, &state, mine)?;
    drop(listener);
    api::exchange(client_id, &code, &verifier, REDIRECT)
}

fn bind(mine: u64) -> Result<TcpListener, Error> {
    let started = Instant::now();
    loop {
        match TcpListener::bind("127.0.0.1:8989") {
            Ok(listener) => {
                listener.set_nonblocking(true).map_err(Error::net)?;
                return Ok(listener);
            }
            // El intento anterior tarda un momento en soltar el puerto.
            Err(_) if started.elapsed() < Duration::from_secs(2) => check(mine)?,
            Err(_) => {
                return Err(Error::Other(
                    tr("Otro programa está usando el puerto 8989. Ciérralo e inténtalo de nuevo.").into(),
                ));
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn check(mine: u64) -> Result<(), Error> {
    if ATTEMPT.load(Ordering::SeqCst) == mine {
        Ok(())
    } else {
        Err(Error::Other(tr("Cancelado").into()))
    }
}

fn wait(listener: &TcpListener, state: &str, mine: u64) -> Result<String, Error> {
    let started = Instant::now();
    while started.elapsed() < PATIENCE {
        check(mine)?;
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = serve(stream, state) {
                    return answer;
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    Err(Error::Other(
        tr("Pasaron cinco minutos sin respuesta de Spotify. Inténtalo de nuevo.").into(),
    ))
}

/// Atiende una visita del navegador. `None` si no era la vuelta de Spotify.
fn serve(mut stream: TcpStream, state: &str) -> Option<Result<String, Error>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut line = String::new();
    let mut reader = BufReader::new(&stream);
    std::io::Read::take(&mut reader, 8192)
        .read_line(&mut line)
        .ok()?;
    let answer = parse(&line, state);
    let (status, text) = match &answer {
        Some(Ok(_)) => ("200 OK", tr("Listo. Ya puedes volver a Fluify y cerrar esta pestaña.")),
        Some(Err(_)) => ("200 OK", tr("No se pudo iniciar sesión. Vuelve a Fluify para ver qué pasó.")),
        None => ("404 Not Found", tr("Aquí no hay nada.")),
    };
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>Fluify</title><body style=\"background:#0b0e14;\
         color:#eef2f7;font:18px system-ui;display:grid;place-items:center;height:100vh;margin:0\">\
         <p>{text}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    answer
}

fn parse(line: &str, state: &str) -> Option<Result<String, Error>> {
    let query = line.strip_prefix("GET /login?")?.split(' ').next()?;
    let get = |key: &str| {
        query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_owned())
    };
    // Sin el `state` que mandamos, la visita no viene de este inicio de sesión.
    if get("state").as_deref() != Some(state) {
        return None;
    }
    Some(match (get("code"), get("error")) {
        (Some(code), _) => Ok(code),
        (_, Some(e)) if e == "access_denied" => {
            Err(Error::Other(tr("Cancelaste el permiso en Spotify.").into()))
        }
        (_, e) => Err(Error::Other(tf!("Spotify respondió: {}", e.unwrap_or_else(|| tr("sin código").into())))),
    })
}

fn random() -> String {
    let mut bytes = [0u8; 48];
    getrandom::fill(&mut bytes).expect(tr("el sistema no da números aleatorios"));
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_acepta_su_propio_inicio_de_sesion() {
        let ok = parse("GET /login?code=abc&state=s1 HTTP/1.1", "s1");
        assert_eq!(ok.unwrap().unwrap(), "abc");
        assert!(parse("GET /login?code=abc&state=otro HTTP/1.1", "s1").is_none());
        assert!(parse("GET /favicon.ico HTTP/1.1", "s1").is_none());
        let denied = parse("GET /login?error=access_denied&state=s1 HTTP/1.1", "s1");
        assert!(denied.unwrap().is_err());
    }

    #[test]
    fn el_verificador_cumple_el_largo_de_pkce() {
        assert_eq!(random().len(), 64);
        assert_ne!(random(), random());
    }
}
