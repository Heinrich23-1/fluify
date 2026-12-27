//! Qué cambió en cada versión: la ventana que aparece después de actualizar.
//! Las notas salen de CAMBIOS.md, que va adentro del programa.

use crate::idioma::tr;
use crate::tf;
use crate::actualizar::{CURRENT, newer};
use crate::app::{Act, App};
use crate::text::{LOGO, Style};
use crate::ui::{Align, OUT, curve, fade, id, mix, rect, rgba};
use crate::view::{ANY, CLOSE, U, b, button, m, n, pill};
use std::time::Instant;

const NOTES: &str = include_str!("../CAMBIOS.md");

/// Las notas en el idioma elegido. Traducidas están desde la 0.6.0.
fn notes() -> &'static str {
    match crate::idioma::now() {
        "en" => include_str!("../idiomas/cambios-en.md"),
        "pt" => include_str!("../idiomas/cambios-pt.md"),
        "fr" => include_str!("../idiomas/cambios-fr.md"),
        "it" => include_str!("../idiomas/cambios-it.md"),
        "de" => include_str!("../idiomas/cambios-de.md"),
        _ => NOTES,
    }
}

#[derive(Debug, PartialEq)]
pub struct Version {
    number: &'static str,
    /// Título y explicación.
    changes: Vec<(&'static str, &'static str)>,
}

pub struct Open {
    versions: Vec<Version>,
    pub since: Instant,
}

fn read(notes: &'static str) -> Vec<Version> {
    let mut all: Vec<Version> = Vec::new();
    for line in notes.lines().map(str::trim) {
        if let Some(number) = line.strip_prefix("## ") {
            all.push(Version { number: number.trim(), changes: Vec::new() });
        } else if let (Some(text), Some(last)) = (line.strip_prefix("- "), all.last_mut()) {
            let (title, rest) = text.strip_prefix("**").and_then(|t| t.split_once(":**")).unwrap_or(("", text));
            last.changes.push((title, rest.trim()));
        }
    }
    all
}

/// En el archivo la explicación sigue al título; acá va en su propio renglón.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

/// Lo que cambió desde la última versión que se vio. Si no se sabe cuál fue, solo lo de esta.
fn since(seen: &str) -> Vec<Version> {
    let fresh = |v: &Version| !newer(v.number, CURRENT) && if seen.is_empty() { v.number == CURRENT } else { newer(v.number, seen) };
    read(notes()).into_iter().filter(fresh).collect()
}

impl App {
    /// Al abrir: si esta versión es nueva para quien ya usaba Fluify, cuenta qué cambió.
    pub fn tell_changes(&mut self) {
        if self.account.seen == CURRENT {
            return;
        }
        let versions = since(&self.account.seen);
        if self.account.refresh_token.is_empty() || versions.is_empty() {
            self.account.seen = CURRENT.to_owned();
            return self.save();
        }
        self.changes = Some(Open { versions, since: Instant::now() });
    }

    pub fn show_changes(&mut self) {
        self.looks = None;
        self.changes = Some(Open { versions: read(notes()), since: Instant::now() });
    }

    pub fn close_changes(&mut self) {
        self.changes = None;
        if self.account.seen != CURRENT {
            self.account.seen = CURRENT.to_owned();
            self.save();
        }
    }
}

pub fn draw(app: &App, ui: &mut U) {
    let Some(open) = &app.changes else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(open.since, 0., 0.45));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fuera cambios"), all, Act::ChangesClose);
    ui.fill(all, 0., fade(rgba(if th.light { 0x00000050 } else { 0x000000b0 }), t));

    let w = 580f32.min(ui.w - 40.);
    let room = w - 80.;
    let title = Style { ..b(16.) };
    // Primero se corta el texto, para saber cuánto ocupa.
    let mut rows = Vec::new();
    let mut tall = 0.;
    for (i, version) in open.versions.iter().enumerate() {
        if i > 0 {
            rows.push((tall + 14., version.number, "", Vec::new()));
            tall += 52.;
        }
        for (name, text) in &version.changes {
            let lines = ui.wrap(&capital(text), n(15.), room - 24., 6);
            let height = if name.is_empty() { 0. } else { 24. } + lines.len() as f32 * 21. + 16.;
            rows.push((tall, "", *name, lines));
            tall += height;
        }
    }
    let (head, foot) = (150., 92.);
    let h = (head + tall + foot).min(ui.h - 60.);
    let r = rect((ui.w - w) / 2., (ui.h - h) / 2., w, h);
    ui.group(t, (0., (1. - t) * 24.), mix(0.96, 1., t), r.center(), |ui| {
        ui.float(r, 24., th.pop);
        ui.block(r);
        ui.clipped(r, 24., |ui| ui.glow(rect(r.x - 160., r.y - 330., 640., 560.), fade(th.g, 0.2)));
        // El logo se llena al aparecer, como en el instalador.
        let full = curve(OUT, ui.since(open.since, 0.15, 1.1));
        let (x, y) = (r.x + 72., r.y + 74.);
        ui.icon(LOGO, x, y, 64., 0., fade(th.tx, 0.13));
        if full > 0.995 {
            ui.logo(x, y, 64.);
        } else {
            ui.filled(LOGO, x, y, 64., full, th.g);
        }
        let number = open.versions.first().map_or(CURRENT, |v| v.number);
        ui.write(r.x + 122., r.y + 62., tr("Qué cambió en Fluify"), b(26.), th.tx, w - 190.);
        ui.write(r.x + 122., r.y + 92., &tf!("Versión {}", number), m(15.), th.g, ANY);
        button(ui, r.right() - 34., r.y + 34., 36., CLOSE, 15., 1.9, th.t2, None, Act::ChangesClose);

        let area = rect(r.x, r.y + head - 14., w, h - head - foot + 14.);
        ui.scroll(id("cambios"), area, |ui, at| {
            for (i, (top, number, name, lines)) in rows.iter().enumerate() {
                let come = curve(OUT, ui.since(open.since, 0.2 + i.min(8) as f32 * 0.07, 0.5));
                let y = area.y + 14. + top - at;
                if y > area.bottom() || y + 180. < area.y {
                    continue;
                }
                ui.group(come, (0., (1. - come) * 14.), 1., (0., 0.), |ui| {
                    if !number.is_empty() {
                        ui.write(r.x + 40., y + 12., &tf!("Versión {}", number), m(15.), th.g, ANY);
                        return;
                    }
                    ui.fill(rect(r.x + 40., y + 6., 8., 8.), 4., th.g);
                    let mut y = y + 10.;
                    if !name.is_empty() {
                        ui.write(r.x + 64., y, name, title, th.tx, room - 24.);
                        y += 24.;
                    }
                    for l in lines {
                        ui.write(r.x + 64., y, l, n(15.), th.t2, room);
                        y += 21.;
                    }
                });
            }
            tall + 14.
        });
        let y = r.bottom() - 70.;
        let wide = ui.measure(tr("Entendido"), b(16.)) + 48.;
        pill(ui, r.right() - 36. - wide, y, 46., tr("Entendido"), None, true, Act::ChangesClose);
        ui.label(r.x + 40., y + 23., tr("Las encuentras en Ajustes."), n(14.), th.mu, ANY, Align::Left);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esta_version_tiene_sus_notas() {
        let all = read(NOTES);
        assert_eq!(all[0].number, CURRENT);
        assert!(all.iter().all(|v| !v.changes.is_empty()));
        assert!(all.iter().flat_map(|v| &v.changes).all(|c| !c.0.is_empty() && !c.1.is_empty()));
    }

    #[test]
    fn las_notas_estan_en_todos_los_idiomas() {
        let here = read(NOTES).remove(0);
        for (code, _) in crate::idioma::all().skip(1) {
            let there = read(std::fs::read_to_string(format!("idiomas/cambios-{code}.md")).unwrap().leak()).remove(0);
            assert_eq!((there.number, there.changes.len()), (CURRENT, here.changes.len()), "{code}");
            assert!(there.changes.iter().all(|c| !c.0.is_empty()), "{code}");
        }
    }

    #[test]
    fn junta_las_versiones_que_no_se_vieron() {
        let numbers = |seen| since(seen).iter().map(|v| v.number).collect::<Vec<_>>();
        assert_eq!(numbers(""), [CURRENT]);
        assert!(numbers(CURRENT).is_empty());
        assert_eq!(numbers("0.2.0").last(), Some(&"0.3.0"));
        assert!(numbers("99.0.0").is_empty());
    }
}
