//! Cambiar el crossfade sin cortar la canción. El reproductor lo lee solo al abrirse, así que hay
//! que reiniciarlo: se espera al final de la canción o a una pausa, y al volver sigue con la misma
//! fila. También se ocupa de retomar lo de la vez pasada hasta que suene de verdad.

use crate::api::{self, Play};
use crate::app::App;
use crate::fila::{MOST, same};
use crate::fundido::{Hush, Step};
use crate::idioma::tr;
use crate::player::{self, Item, Phase, Repeat};
use crate::ultimo::Last;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Espera a que se deje de mover la barra.
const CALM: Duration = Duration::from_millis(1500);
/// Cuánto antes del final se baja el volumen y se reinicia.
const LEAD: u64 = 900;
/// Pedidos a la cuenta antes de arreglarse solo con el reproductor.
const TRIES: u8 = 5;
/// Lo que se agrega a la fila cuando la cuenta no contesta.
const BY_HAND: usize = 30;

/// El último pedido de reproducir. Los de antes se abandonan.
pub static TURN: AtomicU64 = AtomicU64::new(0);

/// Lo que tiene que volver a sonar después de reiniciar el reproductor.
pub struct Comeback {
    last: Last,
    /// La fila de antes. Se muestra mientras tanto, y vacía si no se sabe.
    queue: Vec<Item>,
    /// Las que alguien sumó a mano a la fila de una lista.
    added: Vec<String>,
    /// La fila va canción por canción: el aleatorio de Spotify la volvería a mezclar.
    exact: bool,
    repeat: Option<Repeat>,
    /// En pausa espera a que se le dé reproducir.
    going: bool,
    tries: u8,
    /// Cuándo se pidió, y cuánto esperar antes de pedirlo otra vez.
    sent: Option<(Instant, Duration)>,
    done: Option<Instant>,
}

impl Comeback {
    pub fn new(last: Last) -> Self {
        Self { last, queue: Vec::new(), added: Vec::new(), exact: false, repeat: None, going: false, tries: 0, sent: None, done: None }
    }

    /// Todavía no sonó.
    pub fn pending(&self) -> bool {
        self.done.is_none()
    }
}

/// Qué pedir para que siga `next` y después `queue`. `from`: de dónde salía, empezando por `next`.
fn again(from: Play, next: &str, queue: &[Item], exact: bool) -> Play {
    let loose = matches!(&from, Play::Tracks(all) if all.len() < 2);
    if queue.is_empty() || !exact && !loose {
        return from;
    }
    Play::Tracks(std::iter::once(next.to_owned()).chain(queue.iter().map(|q| q.uri.clone())).collect())
}

impl App {
    /// Si hay que reiniciar el reproductor para que valga lo elegido. Con la cuenta ya encendida no
    /// sirve: así no se apaga ni cambia cuánto dura.
    fn fade_restarts(&self) -> bool {
        let wanted = if self.account.fade_off { 0 } else { self.account.fade };
        match player::account_fade() {
            Some(now) => now == 0 && wanted > 0,
            None => wanted != player::started_fade(),
        }
    }

    /// Se eligió otro crossfade.
    pub fn fade_chosen(&mut self) {
        self.fade_changed = Some(Instant::now());
        if self.account.fade_off {
            if player::account_fade() != Some(0) {
                self.say(tr("Si el crossfade sigue, apágalo en la app de Spotify: Ajustes, Reproducción, Crossfade."));
            }
        } else if self.now.playing && self.away.is_none() && !self.is_own_playing() && self.fade_restarts() {
            self.say(tr("El cambio empieza cuando termine esta canción."));
        }
    }

    /// Lo que le falta a la canción para que empiece la otra, contando el crossfade de ahora.
    fn left_ms(&self) -> u64 {
        let Some(item) = &self.now.item else { return 0 };
        // Con crossfade el reproductor la suele informar ya recortada. Si no, la recorta igual.
        let end = if self.told_ms + 500 < item.ms || !self.twins.knows(&item.uri) { self.told_ms } else { item.ms.saturating_sub(u64::from(player::fade_ms())) };
        end.saturating_sub(self.now.position_ms())
    }

    /// Si cambió el crossfade, reinicia el reproductor cuando no se note. Devuelve cuándo mirar
    /// de nuevo.
    pub fn renew_fade(&mut self) -> Duration {
        let quiet = self.follow_hush().min(self.follow_comeback());
        let Some(since) = self.fade_changed else { return quiet };
        let falling = self.hush.filter(|h| h.step == Step::Down);
        if !self.fade_restarts() {
            // Se arrepintió, o no hace falta: queda como estaba.
            self.fade_changed = None;
            if let Some(h) = falling {
                self.hush = Some(Hush::new(h.volume, Step::Up));
            }
            return Duration::from_millis(1);
        }
        let busy = self.comeback.as_ref().is_some_and(|c| c.going && c.pending());
        if busy || self.hush.is_some() && falling.is_none() || self.away.is_some() || self.is_own_playing()
            || self.now.phase != Phase::Ready || self.line.is_some() || self.expected.is_some()
        {
            return quiet.min(Duration::from_millis(500));
        }
        if since.elapsed() < CALM {
            return quiet.min(CALM - since.elapsed());
        }
        if self.now.playing {
            let left = self.left_ms();
            if left > LEAD {
                // Si la llevaron para atrás justo al final, sigue sonando.
                if let Some(h) = falling {
                    self.hush = Some(Hush::new(h.volume, Step::Up));
                }
                return quiet.min(Duration::from_millis((left - LEAD).clamp(1, 500)));
            }
            match falling {
                None => {
                    self.hush = Some(Hush::new(self.now.volume, Step::Down));
                    return Duration::from_millis(1);
                }
                Some(h) if !h.at(h.since.elapsed().as_secs_f32()).1 => return quiet,
                Some(_) => {}
            }
        }
        self.renew_player();
        Duration::from_millis(100)
    }

    /// Reinicia el reproductor y deja anotado con qué seguir.
    fn renew_player(&mut self) {
        self.fade_changed = None;
        self.keep();
        // Arranca con el volumen de ahora, no con el de la vez pasada.
        self.account.volume = Some(self.hush.map_or(self.now.volume, |h| h.volume));
        let mut going = false;
        if self.rest.is_none()
            && let Some(item) = self.now.item.clone()
        {
            going = self.now.playing;
            let recommended = |q: &Item| self.now.auto.contains(&q.uri);
            let mut queue = self.now.queue.clone();
            // Lo que Spotify recomienda al final no es de la lista: lo vuelve a poner él solo.
            if queue.iter().any(|q| !recommended(q)) {
                queue.retain(|q| !recommended(q));
            }
            let (mut next, mut ms) = (item.clone(), self.now.position_ms());
            if going {
                ms = 0;
                if self.now.repeat != Repeat::Track {
                    if queue.is_empty() { going = false } else { next = queue.remove(0) }
                }
            }
            let foreign = next.uri != item.uri && (recommended(&next) || self.now.added.contains(&next.uri));
            let exact = self.now.shuffle || foreign;
            // Van antes que la lista: más atrás, la misma canción es la de la lista.
            let added = if exact { Vec::new() } else { queue.iter().take_while(|q| self.now.added.contains(&q.uri)).map(|q| q.uri.clone()).collect() };
            let what = again(self.origin(&next.uri).starting(&next.uri), &next.uri, &queue, exact);
            let last = Last { track: crate::view::as_track(&next), ms, what };
            last.save();
            self.rest = Some(last.clone());
            if next.uri != item.uri {
                self.show_item(Some(next));
            }
            self.now.jump(ms);
            self.now.queue.clone_from(&queue);
            self.comeback = Some(Comeback { queue, added, exact, repeat: Some(self.now.repeat), going, ..Comeback::new(last) });
        }
        if let Some(h) = self.hush {
            self.lowered = Some(0);
            self.hush = going.then(|| Hush::new(h.volume, Step::Wait));
        }
        self.told_play = false;
        self.start_player();
    }

    /// El botón de reproducir mientras el reproductor vuelve.
    pub fn toggle_comeback(&mut self) {
        match self.comeback.as_mut().filter(|c| c.going) {
            None => {
                if let Some(c) = &mut self.comeback {
                    c.sent = None;
                }
                self.resume();
            }
            Some(c) => {
                c.going = false;
                c.tries = 0;
                self.rest = Some(c.last.clone());
                self.clicked_play += 1;
                TURN.store(self.clicked_play, Relaxed);
                self.expected = None;
                self.now.place(c.last.ms, false);
            }
        }
    }

    /// Sigue con lo que quedó de la vez pasada, o de antes de reiniciar.
    pub fn resume(&mut self) {
        let Some(last) = self.rest.clone() else { return };
        self.heard.insert(last.track.uri.clone(), crate::hora::now());
        if self.away.is_some() {
            self.comeback = None;
            self.rest = None;
            return self.play_from(last.what, Some(last.track), last.ms);
        }
        let c = self.comeback.get_or_insert_with(|| Comeback::new(last));
        c.going = true;
        self.now.playing = true;
        self.follow_comeback();
    }

    /// Está por volver a sonar.
    pub fn coming(&self) -> bool {
        self.away.is_none() && self.comeback.as_ref().is_some_and(|c| c.going && c.pending())
    }

    /// Pasa de canción mientras el reproductor vuelve. En falso, no había nada por volver.
    pub fn skip_comeback(&mut self, ahead: bool) -> bool {
        if self.away.is_some() {
            self.comeback = None;
        }
        let Some(c) = self.comeback.as_mut().filter(|c| c.pending() && !c.queue.is_empty()) else {
            self.comeback = None;
            return false;
        };
        c.last.ms = 0;
        if ahead {
            let next = c.queue.remove(0);
            c.exact |= c.added.contains(&next.uri);
            if c.exact {
                c.added.clear();
            }
            c.last.what = again(c.last.what.clone().starting(&next.uri), &next.uri, &c.queue, c.exact);
            c.last.track = crate::view::as_track(&next);
            self.show_item(Some(next));
        }
        if let Some(c) = &mut self.comeback {
            (c.tries, c.sent) = (0, None);
            self.rest = Some(c.last.clone());
            self.now.queue.clone_from(&c.queue);
        }
        self.now.jump(0);
        self.resume();
        true
    }

    /// Pide que vuelva la música y mira que suene. Devuelve cuándo mirar de nuevo.
    fn follow_comeback(&mut self) -> Duration {
        let late = Duration::from_secs(60);
        if self.away.is_some() || self.is_own_playing() {
            self.comeback = None;
        }
        let Some(c) = &mut self.comeback else { return late };
        if !c.going && !(self.told_play && c.pending()) {
            return late;
        }
        if !c.going {
            if c.sent.is_some() {
                // Se arrepintió con el pedido ya hecho.
                self.player.say("pause");
            }
            self.came_back();
            return Duration::from_millis(500);
        }
        if let Some(done) = c.done {
            if done.elapsed() > Duration::from_secs(3) {
                // Se ve la fila que tenga el reproductor.
                self.comeback = None;
                self.player.say("get_queue");
                return late;
            }
            return Duration::from_millis(500);
        }
        if self.now.phase != Phase::Ready {
            return Duration::from_millis(200);
        }
        match c.sent {
            // Recién abierto no suena nada que no se le haya pedido.
            Some(_) if self.told_play => {
                self.came_back();
                Duration::from_millis(500)
            }
            Some((at, wait)) if at.elapsed() < wait => (wait - at.elapsed()).min(Duration::from_millis(500)),
            _ if c.tries >= TRIES => {
                self.come_by_hand();
                late
            }
            _ => {
                c.tries += 1;
                c.sent = Some((Instant::now(), Duration::from_secs(20)));
                if let Some(rest) = self.rest.take() {
                    // Mientras estaba en pausa la pudieron mover.
                    c.last.ms = rest.ms;
                }
                if c.tries >= 3 {
                    // Puede que esa canción ya no esté en la lista.
                    c.last.what = again(c.last.what.clone(), &c.last.track.uri, &c.queue, true);
                }
                let (mut last, exact) = (c.last.clone(), c.exact);
                if let Play::Tracks(all) = &mut last.what {
                    all.truncate(MOST);
                }
                if exact {
                    self.set_shuffle(false);
                }
                self.play_from(last.what, Some(last.track), last.ms);
                Duration::from_millis(500)
            }
        }
    }

    /// Lo que contestó Spotify al pedirle que vuelva. En falso, no se estaba esperando nada.
    pub fn comeback_told(&mut self, ok: bool) -> bool {
        let Some(c) = self.comeback.as_mut().filter(|c| c.going && c.pending()) else { return false };
        // Cada pedido ya insiste varios segundos: con dos que fallen alcanza.
        c.tries += if ok { 0 } else { 2 };
        c.sent = Some((Instant::now(), Duration::from_millis(if ok { 5000 } else { 1000 })));
        true
    }

    fn came_back(&mut self) {
        let Some(c) = &mut self.comeback else { return };
        c.done = Some(Instant::now());
        let (added, repeat) = (std::mem::take(&mut c.added), c.repeat);
        if let Play::Tracks(all) = &c.last.what {
            self.tail = all.iter().skip(MOST).cloned().collect();
        }
        added.iter().for_each(|uri| self.line_up(uri));
        if let Some(mode) = repeat.filter(|r| *r != self.told_repeat) {
            self.now.repeat = mode;
            self.player.repeat(mode);
        }
    }

    /// La cuenta no contesta: se le pasa la canción al reproductor, y atrás las que seguían. Con
    /// la canción sola, Spotify llena la fila con recomendaciones.
    fn come_by_hand(&mut self) {
        let Some(c) = self.comeback.take() else { return };
        self.play_by_hand(&c.last.what, c.queue.iter().map(|q| q.uri.clone()).collect());
        if c.last.ms > 0 {
            self.aim = Some((c.last.track.uri.clone(), Instant::now(), c.last.ms));
        }
    }

    /// Sin pasar por la Web API. `queue`: lo que sigue, si se sabe.
    pub fn play_by_hand(&mut self, what: &Play, mut queue: Vec<String>) {
        let Some(first) = what.fallback() else { return };
        self.player.set("play", "uri", first);
        if queue.is_empty() {
            queue = match what {
                Play::Tracks(all) => all.iter().skip(1).cloned().collect(),
                Play::Context { start: Some(start), .. } => {
                    let all = &self.view.tracks;
                    let at = all.iter().position(|t| t.uri == *start).map_or(all.len(), |i| i + 1);
                    all[at..].iter().map(|t| t.uri.clone()).collect()
                }
                Play::Context { .. } => Vec::new(),
            };
        }
        for uri in queue.iter().filter(|u| u.starts_with("spotify:track:")).take(BY_HAND) {
            self.player.set("add_to_queue", "uri", uri.as_str());
        }
    }

    /// Mientras vuelve, la fila es la de antes. Dice si la puso.
    pub fn hold_queue(&mut self) -> bool {
        let Some(c) = self.comeback.as_ref().filter(|c| !c.queue.is_empty()) else { return false };
        if c.done.is_some() && !self.now.queue.is_empty() && same(&self.now.queue, &c.queue) {
            self.comeback = None;
            return false;
        }
        self.now.queue.clone_from(&c.queue);
        if let Some(repeat) = c.repeat {
            self.now.repeat = repeat;
        }
        true
    }
}

/// Le pide a la cuenta que suene acá. Recién abierto, el reproductor puede tardar en figurar.
pub fn play_on_device(api: &api::Api, known: Option<String>, what: &Play, from: u64, turn: u64) -> Result<String, api::Error> {
    if let Some(id) = known
        && api.play(&id, what, from).is_ok()
    {
        return Ok(id);
    }
    let mut problem = api::Error::Other(tr("Spotify no ve el reproductor.").into());
    for wait in [0, 400, 900, 1500, 2500] {
        std::thread::sleep(Duration::from_millis(wait));
        let found = api.device(player::DEVICE)?;
        // Mientras tanto se pudo elegir otra cosa: esta ya no tiene que sonar.
        if TURN.load(Relaxed) != turn {
            break;
        }
        let Some(id) = found else { continue };
        match api.play(&id, what, from) {
            Ok(()) => return Ok(id),
            // Figura, pero todavía no recibe pedidos.
            Err(e @ api::Error::Status(404 | 500..=599, _)) => problem = e,
            Err(e) => return Err(e),
        }
    }
    Err(problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(uris: &[&str]) -> Vec<Item> {
        uris.iter().map(|u| Item { uri: (*u).into(), ..Item::default() }).collect()
    }

    #[test]
    fn vuelve_con_la_misma_fila() {
        let list = Play::Context { uri: "lista".into(), start: Some("b".into()) };
        // De una lista en orden, sigue la lista.
        assert_eq!(again(list.clone(), "b", &items(&["c", "d"]), false), list);
        // Mezclada por Spotify, va una por una.
        let whole = Play::Tracks(["b", "x", "a"].map(String::from).into());
        assert_eq!(again(list.clone(), "b", &items(&["x", "a"]), true), whole);
        // La canción sola haría que Spotify invente lo que sigue.
        assert_eq!(again(Play::Tracks(vec!["b".into()]), "b", &items(&["x", "a"]), false), whole);
        assert_eq!(again(list.clone(), "b", &[], true), list);
    }
}
