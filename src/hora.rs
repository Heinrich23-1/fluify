//! Fechas y horas, lo justo para mostrar cuándo sonó algo.

use crate::idioma::tr;
use crate::tf;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: i64 = 86_400;

/// Días desde 1970 de una fecha del calendario.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Día y mes de un día contado desde 1970.
fn date(day: i64) -> (i64, i64) {
    let z = day + 719_468;
    let of_era = z.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 })
}

/// `2026-12-23T02:49:07.123Z` en segundos desde 1970. Cero si no se entiende.
pub fn parse(iso: &str) -> i64 {
    let part = |from: usize, to: usize| iso.get(from..to).and_then(|s| s.parse::<i64>().ok());
    let read = || Some((part(0, 4)?, part(5, 7)?, part(8, 10)?, part(11, 13)?, part(14, 16)?, part(17, 19)?));
    read().map_or(0, |(y, mo, d, h, mi, s)| days(y, mo, d) * DAY + h * 3600 + mi * 60 + s)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Cuántos días faltan, redondeado para arriba. Cero si ya pasó.
pub fn days_to(at: i64) -> i64 {
    ((at - now()).max(0) + DAY - 1) / DAY
}

/// "23/12", de una fecha como la da Spotify: `2026-12-23`.
pub fn short(iso: &str) -> String {
    let part = |at: std::ops::Range<usize>| iso.get(at).unwrap_or_default().trim_start_matches('0').to_owned();
    tf!("{}/{}", part(8..10), part(5..7))
}

/// "3 de marzo de 2026", de una fecha como la da Spotify. A veces solo trae el año.
pub fn long(iso: &str) -> String {
    let months = [
        tr("enero"), tr("febrero"), tr("marzo"), tr("abril"), tr("mayo"), tr("junio"),
        tr("julio"), tr("agosto"), tr("septiembre"), tr("octubre"), tr("noviembre"), tr("diciembre"),
    ];
    let part = |at: std::ops::Range<usize>| iso.get(at).and_then(|s| s.parse::<usize>().ok());
    let year = iso.get(..4).unwrap_or_default();
    match (part(5..7).and_then(|m| months.get(m.wrapping_sub(1))), part(8..10)) {
        (Some(month), Some(day)) => tf!("{} de {} de {}", day, month, year),
        (Some(month), None) => tf!("{} de {}", month, year),
        _ => year.to_owned(),
    }
}

/// Si pasó en el día de hoy de esta PC.
pub fn today(at: i64) -> bool {
    same_day(at, now(), crate::sys::utc_offset())
}

fn same_day(a: i64, b: i64, offset: i64) -> bool {
    (a + offset).div_euclid(DAY) == (b + offset).div_euclid(DAY)
}

/// La hora de esta PC: "14:32", y a la medianoche "00:05".
pub fn clock() -> String {
    face((now() + crate::sys::utc_offset()).rem_euclid(DAY))
}

fn face(second: i64) -> String {
    format!("{:02}:{:02}", second / 3600, second / 60 % 60)
}

/// Cuándo va a ser: "a las 21:40", "mañana a las 09:05" o "el 25/12 a las 09:05".
pub fn until(at: i64) -> String {
    ahead(at, now(), crate::sys::utc_offset())
}

fn ahead(at: i64, now: i64, offset: i64) -> String {
    let local = at + offset;
    let (day, second) = (local.div_euclid(DAY), local.rem_euclid(DAY));
    let time = face(second);
    match day - (now + offset).div_euclid(DAY) {
        ..=0 => tf!("a las {}", time),
        1 => tf!("mañana a las {}", time),
        _ => {
            let (d, m) = date(day);
            tf!("el {}/{} a las {}", d, m, time)
        }
    }
}

/// "Hoy 14:32", "Ayer 09:05" o "21/12 23:10".
pub fn label(at: i64) -> String {
    describe(at, now(), crate::sys::utc_offset())
}

fn describe(at: i64, now: i64, offset: i64) -> String {
    let local = at + offset;
    let (day, second) = (local.div_euclid(DAY), local.rem_euclid(DAY));
    let time = face(second);
    match (now + offset).div_euclid(DAY) - day {
        0 => tf!("Hoy {}", time),
        1 => tf!("Ayer {}", time),
        _ => {
            let (d, m) = date(day);
            tf!("{}/{} {}", d, m, time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_cuando_sono_en_la_hora_local() {
        let at = parse("2026-12-23T02:49:07.123Z");
        assert_eq!(at, 1_797_994_147);
        let buenos_aires = -3 * 3600;
        assert_eq!(ahead(at, at - 60, buenos_aires), "a las 23:49");
        assert_eq!(ahead(at, at - DAY, buenos_aires), "mañana a las 23:49");
        assert_eq!(ahead(at, at - 3 * DAY, buenos_aires), "el 22/12 a las 23:49");
        assert_eq!(describe(at, at + 60, buenos_aires), "Hoy 23:49");
        assert_eq!(describe(at, at + 3600, buenos_aires), "Ayer 23:49");
        assert_eq!(describe(at, at + 5 * DAY, buenos_aires), "22/12 23:49");
        assert_eq!(describe(parse("2028-02-29T12:05:00Z"), at, 0), "29/2 12:05");
        assert!(!same_day(at, at + 3600, buenos_aires));
        assert_eq!([face(5 * 60), face(9 * 3600 + 5 * 60)], ["00:05", "09:05"]);
        assert_eq!(parse("ayer"), 0);
    }
}
