//! Estado de la app y lo que hace cada botón. No dibuja: eso está en `view`.

use crate::tf;
use crate::actualizar::{self, Release};
use crate::api::{self, Api, Move, Page, Play, Source, Tile, Track};
use crate::arrastre::Drag;
use crate::dispositivos::Away;
use crate::fundido::{Hush, Step};
use crate::novedades::News;
use crate::covers::Loaded;
use crate::foto::Photo;
use crate::fila::{Line, Undo};
use crate::repetidas::Inside;
use crate::mezcla;
use crate::biografia::Life;
use crate::idioma::tr;
use crate::inicio::Intro;
use crate::musica::{Music, is_own};
use crate::player::{self, Now, Phase, Player, Repeat};
use crate::store::Account;
use crate::ui::THEMES;
use crate::ultimo::Last;
use crate::{busca, hora, login, sys};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Tope de canciones sueltas que se mandan juntas a reproducir.
const BATCH: usize = 100;
/// Pasado este rato, al volver a algo ya cargado se pide de nuevo por atrás.
const STALE: Duration = Duration::from_secs(600);
/// Lo que se espera desde el último cambio del crossfade para pasárselo al reproductor.
/// Diferencia de lugar en la canción que ya se nota, en milésimos.
const LATE: u64 = 2500;
const FADE_CALM: Duration = Duration::from_millis(1500);
/// Sin tocar nada este rato, con música, empieza el modo ambiente.
const QUIET: Duration = Duration::from_secs(120);

/// Todo lo que se puede tocar.
#[derive(Clone, Debug)]
pub enum Act {
    Home,
    Likes,
    Back,
    Search,
    CloseSearch,
    AllResults,
    Looks,
    Theme(usize),
    Layout(usize),
    /// Achica o agranda lo que suena en Escenario.
    Fold,
    /// Cómo queda la barra lateral de Riel: automática, abierta o angosta.
    Rail(u8),
    /// Abre o cierra las opciones de la barra lateral.
    RailMenu,
    Open(Tile),
    /// Reproduce una lista o un álbum desde el principio.
    PlayTile(String),
    PlayAll,
    Mix,
    /// Canción de una lista, con o sin agrandar la portada.
    Song(List, usize, bool),
    Enqueue(Track),
    Like(String),
    Keep(Tile, bool),
    /// Trae más canciones del artista que se está viendo.
    MoreSongs,
    /// Abre o cierra la lista de idiomas.
    Tongues,
    Queue(usize),
    Grow,
    Shrink,
    Toggle,
    Next,
    Previous,
    Shuffle,
    Repeat,
    Web(String),
    Focus(Field),
    LogIn,
    LogOut,
    Install,
    Later,
    SetUp,
    CopyRedirect,
    /// No hace nada: la zona solo evita que el clic pase de largo.
    Nothing,
    Stats(u8),
    Game,
    GameAuto,
    Ungame,
    /// Apariencia o ajustes.
    Tab(u8),
    Mini,
    Ambient,
    AmbientAuto,
    /// Ver la letra o la fila en la portada grande.
    Words(bool),
    WordsOff,
    SeekTo(u64),
    Waves,
    /// Pone o saca los adornos de Navidad, y los de Año Nuevo.
    Xmas,
    NewYear,
    /// Muestra el cambio de año o la Navidad, o lo cierra.
    Toast,
    Carol,
    ToastEnd,
    Startup,
    /// Menú de una canción. `true` si es de la lista que se está viendo.
    Menu(Track, bool),
    MenuLists,
    MenuBack,
    MenuClose,
    /// Cierra el menú y hace lo elegido.
    Pick(Box<Act>),
    /// Menú de una lista.
    ListMenu(Tile),
    /// Abre el cuadro para crear, renombrar o borrar una lista.
    Ask(Ask),
    AskClose,
    AskDone,
    Edit(Edit),
    Deny,
    /// Elegir una imagen del disco para una lista.
    Picture(Tile),
    /// Parte de la foto que queda.
    Crop(u8),
    Profile,
    /// Muestra entero un grupo de una página, o lo achica.
    Unfold(&'static str),
    CopyLink(String),
    /// Minimizar, maximizar o cerrar la ventana.
    Window(u8),
    /// Empieza a llevar una canción, o todas las elegidas.
    Drag(List, usize),
    /// Suelta lo que se lleva: adelante de esa fila, en una lista, en Me gusta o en una lista nueva.
    DropBefore(usize),
    DropList(Tile),
    DropLiked,
    DropNew,
    LikeAll(Vec<Track>, bool),
    EnqueueAll(Vec<Track>),
    /// Menú de las canciones elegidas.
    PickMenu,
    Unpick,
    /// Lista de dispositivos.
    Devices,
    /// Lleva la música a otro dispositivo, o la trae a esta PC.
    SendTo(api::Device),
    BringBack,
    News,
    Explore,
    Diary,
    /// La semana, el mes o todo.
    DiaryRange(u8),
    /// Hace sonar la canción de la semana.
    DiaryPlay,
    DiaryOff,
    DiaryClear,
    /// El resumen del mes de ese día.
    Recap(i64),
    RecapStep(bool),
    RecapEnd,
    Genre(usize),
    /// Renovar el reproductor antes de que venza.
    Renew,
    /// Cierra el aviso de abajo.
    Hush,
    UpdateNow,
    /// Vacía el buscador.
    ClearSearch,
    /// Arrastrar un álbum o una lista enteros.
    DragTile(Tile),
    /// Buscar ahora una versión nueva de Fluify.
    UpdateLook,
    /// Elegir a mano dónde está Soloist.
    FindPlayer,
    UpdateAuto,
    Changes,
    ChangesClose,
    /// Abre o cierra el panel de la fila.
    Shelf,
    LineLift(usize),
    LineDrop(usize),
    LineRemove(usize),
    Undo,
    /// Fija una lista arriba de las demás, o la suelta.
    Pin(Tile),
    /// Formas de ordenar las listas: abrirlas, y elegir una.
    OrderMenu,
    OrderBy(u8),
    /// Ordena las canciones por esa columna.
    Sort(crate::columnas::Column),
    /// Pasa de cuánto dura la canción a cuánto le falta.
    Remain,
    /// Cambiar de lugar una lista: levantarla, y soltarla adelante de otra.
    ListLift(Tile),
    ListBefore(usize),
    /// Idioma y transición entre canciones.
    /// La música propia: abrirla, sumar archivos o una carpeta, y sacar canciones.
    Own,
    OwnAdd(bool),
    OwnRemove(Vec<Track>),
    /// Borra lo escrito para buscar en la lista.
    ClearFilter,
    Language(&'static str),
    /// Prende o apaga el crossfade.
    Fade,
    /// Menos animaciones.
    Calm,
    /// Prende o apaga el ecualizador, y uno ya armado.
    Equal,
    /// Abre o cierra el ecualizador al lado de lo que suena.
    Tuner,
    Preset([i8; 6]),
    /// Saca del inicio una playlist hecha por Spotify.
    /// Silencia, o vuelve al volumen de antes.
    Mute,
    /// Pantalla completa.
    Full,
    /// Vuelve a un lugar del que se volvió.
    Ahead,
    /// Busca otra vez algo ya buscado, o lo borra del historial. Sin nada, lo borra todo.
    Recall(String),
    Unsearch(Option<String>),
    /// Muestra la biografía entera, o solo el comienzo.
    Life,
    Chime,
}

/// Un cambio en las listas de la cuenta.
#[derive(Clone, Debug)]
pub enum Edit {
    /// `old`: las que ya estaban y quedaron afuera. Nada si todavía no se miró.
    Add { tracks: Vec<Track>, list: String, name: String, old: Option<Vec<Track>> },
    /// Lista nueva, vacía o con canciones adentro.
    Create { tracks: Vec<Track>, name: String },
    Rename { list: String, name: String },
    Picture { list: String, name: String, photo: Photo },
    /// La saca de la biblioteca.
    Drop { list: String, name: String },
    Remove { tracks: Vec<Track>, list: String, name: String },
    /// Vuelve a poner las que se quitaron, cada una en su lugar.
    Restore { tracks: Vec<Track>, list: String, name: String },
    /// Cambia el orden. `seen`: ya se ve así en la pantalla.
    Order { list: String, moves: Vec<Move>, seen: bool },
    /// Sigue a un artista o guarda un álbum, o lo contrario.
    Keep { tile: Tile, on: bool },
}

/// Lo que pregunta el cuadro de las listas.
#[derive(Clone, Debug)]
pub enum Ask {
    /// Lista nueva, con estas canciones.
    New(Vec<Track>),
    Rename(Tile),
    Drop(Tile),
    /// Vista previa de la imagen nueva.
    Picture(Tile, Photo),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum List {
    View,
    Liked,
    Found,
    /// Lo que suena.
    Now,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Search,
    ClientId,
    Key,
    List,
    /// Buscar en la lista que se está viendo.
    Filter,
}

/// Texto que se está escribiendo.
#[derive(Default)]
pub struct Input {
    pub text: String,
    /// Posición del cursor, en letras.
    pub at: usize,
    /// Donde empezó la selección, si hay. Termina en el cursor.
    from: Option<usize>,
}

impl Input {
    pub fn new(text: &str) -> Self {
        Self { text: text.to_owned(), at: text.chars().count(), from: None }
    }

    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0)
    }

    fn long(&self) -> usize {
        self.text.chars().count()
    }

    pub fn before(&self) -> &str {
        &self.text[..self.byte(self.at)]
    }

    /// Lo elegido, en bytes de `text`.
    pub fn chosen(&self) -> Option<std::ops::Range<usize>> {
        let from = self.from.filter(|f| *f != self.at)?;
        Some(self.byte(from.min(self.at))..self.byte(from.max(self.at)))
    }

    pub fn choose_all(&mut self) {
        (self.from, self.at) = (Some(0), self.long());
    }

    /// Elige la palabra que está en `at`.
    pub fn choose_word(&mut self, at: usize) {
        let all: Vec<char> = self.text.chars().collect();
        let part = |c: &char| !c.is_whitespace();
        let start = at - all[..at].iter().rev().take_while(|c| part(c)).count();
        let end = at + all[at..].iter().take_while(|c| part(c)).count();
        (self.from, self.at) = (Some(start), end);
    }

    /// Saca lo elegido. Devuelve si había algo.
    pub fn cut(&mut self) -> bool {
        let chosen = self.chosen();
        let from = self.from.take();
        let Some(range) = chosen else { return false };
        self.at = self.at.min(from.unwrap_or(self.at));
        self.text.replace_range(range, "");
        true
    }

    pub fn insert(&mut self, new: &str) {
        self.cut();
        let new: String = new.chars().filter(|c| !c.is_control()).take(300).collect();
        let at = self.byte(self.at);
        self.text.insert_str(at, &new);
        self.at += new.chars().count();
    }

    /// Borra lo elegido o una letra: la anterior, o la siguiente si `ahead`. `word`: hasta el final de la palabra.
    pub fn erase(&mut self, ahead: bool, word: bool) {
        if self.cut() {
            return;
        }
        self.go(if ahead { 1 } else { -1 }, word, true);
        self.cut();
    }

    /// Mueve el cursor. `keep`: elige lo que va pasando.
    pub fn go(&mut self, to: isize, word: bool, keep: bool) {
        let goal = if word {
            let all: Vec<char> = self.text.chars().collect();
            let mut at = self.at;
            let step = |at: usize| if to < 0 { at.checked_sub(1) } else { (at < all.len()).then_some(at) };
            for blank in [true, false] {
                while let Some(i) = step(at).filter(|i| all[*i].is_whitespace() == blank) {
                    at = if to < 0 { i } else { i + 1 };
                }
            }
            at
        } else if !keep && let Some(from) = self.from.filter(|f| *f != self.at) && to.abs() == 1 {
            // Con algo elegido, la flecha lleva a esa punta.
            if to < 0 { from.min(self.at) } else { from.max(self.at) }
        } else {
            self.at.saturating_add_signed(to)
        };
        self.put(goal, keep);
    }

    /// Pone el cursor en una letra.
    pub fn put(&mut self, at: usize, keep: bool) {
        self.from = keep.then(|| self.from.unwrap_or(self.at));
        self.at = at.min(self.long());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// `None` es el inicio.
    pub source: Option<Source>,
    pub title: String,
    pub note: String,
    pub cover: String,
}

impl Place {
    pub fn home() -> Self {
        Self { source: None, title: String::new(), note: String::new(), cover: String::new() }
    }

    pub fn own() -> Self {
        Self { source: Some(Source::Own), title: tr("Tu música").into(), ..Self::home() }
    }
}

pub struct View {
    pub place: Place,
    pub tiles: Vec<Tile>,
    pub tracks: Vec<Track>,
    pub next: Option<usize>,
    pub loading: bool,
    pub problem: String,
    pub groups: Vec<(&'static str, Vec<Tile>)>,
    /// Grupos que se ven enteros.
    pub unfolded: Vec<&'static str>,
    /// Hay más para mostrar si se da un permiso.
    pub partial: bool,
    /// De la página de un artista.
    pub about: Option<api::About>,
    /// De un artista: en cuántos de sus discos ya se buscaron canciones.
    pub dug: usize,
    pub digging: bool,
    /// Cuántas tiene la lista en Spotify.
    pub total: usize,
    pub since: Instant,
    /// Cuándo se terminó de pedir, para saber si conviene mirar de nuevo.
    born: Instant,
    /// Falló una página de las que se piden solas: se espera un poco.
    rest: Option<Instant>,
    /// Las respuestas de una vista que ya se cerró traen otro número y se descartan.
    ticket: u64,
}

impl View {
    fn new(place: Place, ticket: u64) -> Self {
        // El inicio, las novedades y la música propia no se piden como una lista.
        let local = matches!(place.source, None | Some(Source::News | Source::Own | Source::Explore | Source::Diary));
        Self {
            place,
            tiles: Vec::new(),
            tracks: Vec::new(),
            next: if local { None } else { Some(0) },
            loading: false,
            problem: String::new(),
            groups: Vec::new(),
            unfolded: Vec::new(),
            partial: false,
            about: None,
            dug: 0,
            digging: false,
            total: 0,
            since: Instant::now(),
            born: Instant::now(),
            rest: None,
            ticket,
        }
    }

    /// Una lista, un álbum o Me gusta: se traen enteros, sin esperar a llegar al final.
    pub fn whole(&self) -> bool {
        match &self.place.source {
            Some(Source::Liked) => true,
            Some(Source::Item(uri)) => !uri.starts_with("spotify:artist:"),
            _ => false,
        }
    }

    /// Vale la pena guardarla para cuando se vuelva.
    fn worth(&self) -> bool {
        let source = matches!(self.place.source, Some(Source::Liked | Source::Item(_) | Source::Stats(_) | Source::Profile | Source::Search(_) | Source::Genre(_)));
        source && self.problem.is_empty() && !self.partial && self.about.as_ref().is_none_or(|a| a.limit.is_empty()) && !(self.tracks.is_empty() && self.tiles.is_empty() && self.groups.is_empty())
    }
}

#[derive(Default)]
pub struct Library {
    pub lists: Vec<Tile>,
    pub albums: Vec<Tile>,
    /// El orden en que Spotify dio las listas.
    pub first: Vec<String>,
    /// Discos de lo último que sonó.
    pub recent: Vec<Tile>,
    pub liked: Vec<Track>,
    /// Página siguiente de listas y de álbumes.
    more: [Option<usize>; 2],
    busy: bool,
    pub ready: bool,
    /// No había red: se vuelve a pedir.
    again: Option<Instant>,
}

pub struct Big {
    pub since: Instant,
    /// De dónde sale la línea.
    pub from: (f32, f32),
    pub closing: Option<Instant>,
}

/// Paso de una portada a otra.
pub struct Swap {
    pub since: Instant,
    pub old: String,
    pub ahead: bool,
}

pub struct Finder {
    pub since: Instant,
    pub page: Page,
    /// Lo que corresponde a `page`.
    pub shown: String,
    pub sel: usize,
    pub busy: bool,
    due: Option<Instant>,
    ticket: u64,
}

/// Menú de opciones de una canción.
pub struct Menu {
    /// Una, o todas las elegidas.
    pub tracks: Vec<Track>,
    pub since: Instant,
    pub from: (f32, f32),
    /// Lista de la que se puede quitar: uri y nombre.
    pub remove: Option<(String, String)>,
    /// Se está eligiendo a qué lista va.
    pub lists: bool,
}

/// Menú de opciones de una lista.
pub struct ListMenu {
    pub tile: Tile,
    pub since: Instant,
    pub from: (f32, f32),
}

/// Lo último que se buscó u ordenó en la lista a la vista, para no rehacerlo en cada cuadro.
#[derive(Default)]
struct Sifted {
    query: String,
    sort: Option<(crate::columnas::Column, bool)>,
    ticket: u64,
    count: usize,
    rows: Rc<Vec<usize>>,
}

/// Modo juego.
#[derive(Default)]
pub struct Game {
    /// El juego detectado, mientras siga abierto.
    pub found: Option<String>,
    /// Fluify está achicado a la barra.
    pub on: bool,
    /// Barra escondida con el atajo.
    pub hidden: bool,
}

pub struct App {
    pub account: Account,
    pub api: Option<Arc<Api>>,
    pub player: Player,
    pub now: Now,
    pub view: View,
    pub history: Vec<Place>,
    /// Lugares de los que se volvió.
    pub future: Vec<Place>,
    /// Lo que ya se abrió, de lo más viejo a lo más nuevo: al volver no se carga otra vez.
    seen: Vec<View>,
    /// Canciones que coinciden con lo que se busca en la lista, y para qué se calcularon.
    sifted: RefCell<Sifted>,
    pub music: Music,
    pub playing_own: Option<crate::propias::Playing>,
    pub own_turn: u64,
    pub deck: Option<crate::tocador::Deck>,
    /// Archivos leídos y por leer.
    pub reading_own: Option<(usize, usize)>,
    /// Cuándo cambió el crossfade, hasta que el reproductor lo sepa.
    fade_changed: Option<Instant>,
    /// Al volver el reproductor hay que seguir sonando.
    back_to_play: bool,
    /// Mientras el reproductor se reinicia por un ajuste.
    hush: Option<Hush>,
    /// El último volumen que se le mandó en ese rato.
    lowered: Option<u8>,
    /// Cambios en listas que Spotify todavía no confirmó.
    editing: usize,
    pub library: Library,
    pub likes: HashMap<String, bool>,
    pub season: crate::fiestas::Season,
    pub toast: Option<crate::fiestas::Toast>,
    asked: HashSet<String>,
    pub finder: Option<Finder>,
    pub inputs: HashMap<Field, Input>,
    pub focus: Option<Field>,
    pub big: Option<Big>,
    pub swap: Option<Swap>,
    pub ahead: bool,
    pub looks: Option<Instant>,
    pub looks_tab: u8,
    /// Cuándo se pasó a esa sección.
    pub looks_since: Instant,
    pub rail_menu: Option<Instant>,
    /// Formas de ordenar las listas: desde cuándo, y dónde se tocó.
    pub order_menu: Option<(Instant, (f32, f32))>,
    /// La columna por la que se ordenó cada lista de canciones, y si va de mayor a menor.
    pub sorts: HashMap<String, (crate::columnas::Column, bool)>,
    /// Tamaño que se está eligiendo; se aplica al soltar.
    pub sizing: Option<i32>,
    pub mini: bool,
    pub maximized: bool,
    /// Botón de la ventana recién tocado.
    pub window: Option<u8>,
    pub ambient: Option<Instant>,
    /// Última vez que se tocó algo.
    pub touched: Instant,
    /// Escondido junto al reloj.
    pub tray: bool,
    /// Arranca con Windows.
    pub startup: bool,
    /// Lo de la vez pasada, que se muestra en pausa hasta que se le da play.
    pub rest: Option<Last>,
    /// De dónde sale lo que suena.
    source: Option<Play>,
    kept: Instant,
    skip_after: bool,
    pub layout_since: Instant,
    /// Escenario achicado, con más lugar para las listas.
    pub low: bool,
    pub notice: Option<(String, Instant)>,
    pub menu: Option<Menu>,
    pub list_menu: Option<ListMenu>,
    pub ask: Option<(Ask, Instant)>,
    /// Cambio que espera un permiso de Spotify.
    pub denied: Option<(Edit, Instant)>,
    pub twins: crate::gemelas::Twins,
    pub profile: api::Profile,
    /// El explorador de archivos está abierto.
    pub choosing: bool,
    /// Imágenes recién cambiadas. Spotify puede tardar en devolver la nueva.
    painted: HashMap<String, (String, Instant)>,
    /// Listas borradas que todavía se están yendo, y desde cuándo.
    pub leaving: Vec<(String, Instant)>,
    /// Cuándo se fue la última.
    pub settled: Option<Instant>,
    pub game: Game,
    /// Lo que empezó a sonar desde que se abrió, y cuándo.
    heard: HashMap<String, i64>,
    mixing: bool,
    pub setup_hidden: bool,
    pub intro: Option<Intro>,
    /// Desde cuándo Soloist dice que no está vinculado.
    pub unlinked: Option<Instant>,
    pub setup_problem: String,
    pub logging_in: bool,
    pub installing: bool,
    pub archive: bool,
    /// Soloist en la carpeta que se eligió a mano.
    pub chosen_player: Option<PathBuf>,
    /// Se está preguntando si hay otra versión de Fluify.
    pub checking: bool,
    pub copied: bool,
    pub step: u8,
    pub memory: String,
    /// Portadas recién bajadas, que la ventana pasa a la placa de video.
    pub covers: Vec<Loaded>,
    /// Tema nuevo y punto desde donde se abre.
    pub theme_change: Option<(usize, (f32, f32))>,
    /// Punto del último clic.
    pub click: (f32, f32),
    device: Option<String>,
    clicked_play: u64,
    /// Canción recién elegida, hasta que el reproductor la confirme.
    pub expected: Option<(String, Instant, u64)>,
    /// La canción que se pidió desde la mitad, y desde dónde.
    aim: Option<(String, Instant, u64)>,
    volume_sent: Instant,
    slow: Option<Instant>,
    /// Filas elegidas de la lista que se está viendo, y desde cuál se extiende con Mayús.
    pub picks: std::collections::BTreeSet<usize>,
    pub anchor: usize,
    /// Control y Mayús en el último clic.
    pub held: (bool, bool),
    pub drag: Option<Drag>,
    /// Lo que se acaba de soltar en algún lado, que se achica ahí.
    pub dropped: Option<Drag>,
    /// La música suena en otro dispositivo.
    pub away: Option<Away>,
    /// Ya se buscaron las playlists compartidas.
    pub sought_joint: bool,
    /// Cuándo se preguntó por última vez en qué otro dispositivo suena.
    pub sought: Option<Instant>,
    /// Lista de dispositivos abierta: desde cuándo y dónde se tocó.
    pub picker: Option<(Instant, (f32, f32))>,
    /// El ecualizador abierto fuera de Ajustes: desde cuándo y dónde se tocó.
    pub tuner: Option<(Instant, (f32, f32))>,
    pub around: Vec<api::Device>,
    pub around_known: bool,
    pub news: News,
    /// Las portadas de Explorar, y si se están buscando.
    pub genres: crate::explorar::Covers,
    pub diary: crate::bitacora::Diary,
    /// La semana, el mes o todo, y las veces de cada canción que se muestra.
    pub diary_range: u8,
    /// Cuándo se pidió borrarla, para confirmar.
    diary_asked: Option<Instant>,
    pub diary_times: Vec<u32>,
    /// La foto de cada artista de la Bitácora, por su uri. Vacía si no tiene o si no llegó.
    pub photos: HashMap<String, String>,
    pub recap: Option<crate::diario::Recap>,
    pub gathering: bool,
    /// Artistas mirados y por mirar.
    pub looking: Option<(usize, usize)>,
    /// Artistas que quedaron para la próxima vez que se abra Novedades.
    pub unseen: usize,
    pub news_turn: u64,
    /// Cuándo vence el reproductor, en segundos desde 1970.
    pub expires: Option<i64>,
    pub renewing: bool,
    /// Se cerró el aviso del reproductor o el de la versión nueva.
    pub hushed: (bool, bool),
    /// Versión nueva ya bajada.
    pub update: Option<(Release, std::path::PathBuf)>,
    pub update_note: String,
    /// La lista de idiomas está abierta.
    pub tongues: Option<Instant>,
    checked: Option<Instant>,
    failed_check: bool,
    /// Se está por cerrar para instalar la versión nueva.
    pub updating: Option<Instant>,
    pub changes: Option<crate::cambios::Open>,
    /// El panel de la fila está abierto.
    pub shelf: bool,
    /// La fila que se ordenó, hasta que el reproductor la tenga.
    pub line: Option<Line>,
    /// Lo que no entró al pasarle la fila.
    pub tail: Vec<String>,
    pub asked_line: String,
    /// Cuándo se saltó en la fila, y cómo queda cuando el reproductor llegue.
    pub leapt: Option<Instant>,
    pub landing: Option<Vec<player::Item>>,
    /// Volumen de antes de silenciar.
    muted: Option<u8>,
    /// Pantalla completa.
    pub full: bool,
    /// Imágenes armadas para las listas que no tienen. Vacía: se está buscando, o no hay.
    faces: HashMap<String, Option<String>>,
    /// Imágenes que Spotify anuncia y no se pueden bajar.
    broken: HashSet<String>,
    /// Biografías ya pedidas. Vacía: todavía no llegó. Vacía adentro: no hay.
    pub lives: HashMap<String, Option<Option<Life>>>,
    pub life_open: bool,
    pub words: Option<crate::letras::Words>,
    /// Canciones de la fila que se le preguntaron a la cuenta. Vacía: todavía no contestó.
    pub known: HashMap<String, Option<player::Item>>,
    pub undo: Option<Undo>,
    /// Se soltó un álbum o una lista y todavía están llegando sus canciones.
    pub awaited: Option<(Act, crate::arrastre::Drag)>,
    /// Dónde empieza el texto de cada campo, y su letra: para saber qué letra se toca.
    pub written: RefCell<HashMap<Field, (f32, crate::text::Style)>>,
    /// Qué hay adentro de cada lista que se puede cambiar.
    pub inside: HashMap<String, Inside>,
    pub reading: bool,
    /// Primera de las listas ofrecidas que se ve.
    pub look_from: Cell<usize>,
    /// Hay que cerrar la ventana.
    pub quit: bool,
    opened: Instant,
}

type Job = Box<dyn FnOnce() + Send>;
/// Un pedido para la ventana.
pub type Letter = Box<dyn FnOnce(&mut App) + Send>;

static POST: Mutex<Option<(Sender<Letter>, fn())>> = Mutex::new(None);

/// Prepara el buzón. `wake` despierta a la ventana.
pub fn mailbox(wake: fn()) -> std::sync::mpsc::Receiver<Letter> {
    let (tx, rx) = channel();
    *POST.lock().unwrap() = Some((tx, wake));
    rx
}

/// Ejecuta `f` en el hilo de la ventana, desde cualquier otro.
pub fn post(f: impl FnOnce(&mut App) + Send + 'static) {
    if let Some((tx, wake)) = &*POST.lock().unwrap() {
        let _ = tx.send(Box::new(f));
        wake();
    }
}

/// Dos hilos para la red: una lista lenta no retrasa un clic en reproducir.
pub fn job(f: impl FnOnce() + Send + 'static) {
    static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);
    let mut queue = QUEUE.lock().unwrap();
    let sender = queue.get_or_insert_with(|| {
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..2 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let next = rx.lock().unwrap().recv();
                    match next {
                        Ok(job) => job(),
                        Err(_) => return,
                    }
                }
            });
        }
        tx
    });
    let _ = sender.send(Box::new(f));
}

/// Cambios que tienen que llegar a Spotify en el orden en que se hicieron.
pub fn serial(f: impl FnOnce() + Send + 'static) {
    static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);
    let mut queue = QUEUE.lock().unwrap();
    let sender = queue.get_or_insert_with(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || rx.into_iter().for_each(|job| job()));
        tx
    });
    let _ = sender.send(Box::new(f));
}

fn new_player() -> Player {
    Player::new(
        |now| post(move |app| app.player_changed(now)),
        |error| post(move |app| app.say(&tf!("El reproductor respondió: {}", error))),
    )
}

impl App {
    pub fn new() -> Self {
        let account = Account::load();
        crate::idioma::set(&account.language);
        let inputs = HashMap::from([
            (Field::Search, Input::default()),
            (Field::ClientId, Input::new(&account.client_id)),
            (Field::Key, Input::new(&account.soloist_key)),
            (Field::List, Input::default()),
            (Field::Filter, Input::default()),
        ]);
        let mut app = Self {
            api: None,
            player: new_player(),
            now: Now::default(),
            view: View::new(Place::home(), 0),
            history: Vec::new(),
            future: Vec::new(),
            seen: Vec::new(),
            sifted: RefCell::default(),
            music: Music::load(),
            playing_own: None,
            own_turn: 0,
            deck: None,
            reading_own: None,
            fade_changed: None,
            back_to_play: false,
            hush: None,
            lowered: None,
            editing: 0,
            library: Library::default(),
            likes: HashMap::new(),
            season: crate::fiestas::Season::default(),
            toast: None,
            asked: HashSet::new(),
            finder: None,
            inputs,
            focus: None,
            big: None,
            swap: None,
            ahead: true,
            looks: None,
            looks_tab: 0,
            looks_since: Instant::now(),
            rail_menu: None,
            order_menu: None,
            sorts: HashMap::new(),
            sizing: None,
            mini: false,
            maximized: false,
            window: None,
            ambient: None,
            touched: Instant::now(),
            tray: false,
            startup: sys::starts_with_windows(),
            rest: None,
            source: None,
            kept: Instant::now(),
            skip_after: false,
            layout_since: Instant::now(),
            low: false,
            notice: None,
            menu: None,
            list_menu: None,
            ask: None,
            denied: None,
            twins: crate::gemelas::Twins::default(),
            profile: api::Profile::default(),
            choosing: false,
            painted: HashMap::new(),
            leaving: Vec::new(),
            settled: None,
            game: Game::default(),
            heard: HashMap::new(),
            mixing: false,
            setup_hidden: false,
            intro: (!account.calm).then(Intro::new),
            unlinked: None,
            setup_problem: String::new(),
            logging_in: false,
            installing: false,
            archive: false,
            chosen_player: None,
            checking: false,
            copied: false,
            step: 0,
            memory: String::new(),
            covers: Vec::new(),
            theme_change: None,
            click: (0., 0.),
            device: None,
            clicked_play: 0,
            expected: None,
            aim: None,
            volume_sent: Instant::now(),
            slow: None,
            picks: Default::default(),
            anchor: 0,
            held: (false, false),
            drag: None,
            dropped: None,
            away: None,
            sought: None,
            picker: None,
            tuner: None,
            around: Vec::new(),
            around_known: false,
            news: News::load(),
            genres: crate::explorar::Covers::load(),
            diary: crate::bitacora::Diary::load(),
            diary_range: 0,
            diary_asked: None,
            diary_times: Vec::new(),
            photos: HashMap::new(),
            recap: None,
            gathering: false,
            looking: None,
            unseen: 0,
            news_turn: 0,
            expires: None,
            renewing: false,
            hushed: (false, false),
            update: None,
            update_note: String::new(),
            tongues: None,
            checked: None,
            failed_check: false,
            updating: None,
            changes: None,
            shelf: false,
            line: None,
            tail: Vec::new(),
            sought_joint: false,
            asked_line: String::new(),
            leapt: None,
            landing: None,
            muted: None,
            full: false,
            faces: HashMap::new(),
            broken: HashSet::new(),
            lives: HashMap::new(),
            life_open: false,
            words: None,
            known: HashMap::new(),
            undo: None,
            awaited: None,
            written: RefCell::default(),
            inside: HashMap::new(),
            reading: false,
            look_from: Cell::new(0),
            quit: false,
            opened: Instant::now(),
            account,
        };
        if !app.account.refresh_token.is_empty() {
            app.connect(api::Tokens {
                access: String::new(),
                refresh: app.account.refresh_token.clone(),
                scopes: String::new(),
                expires: Instant::now(),
            });
            if let Some(last) = Last::load() {
                app.now.item = Some(item_of(last.track.clone()));
                app.now.jump(last.ms);
                app.twins.guess(&last.track);
                app.ask_likes(std::slice::from_ref(&last.track));
                app.rest = Some(last);
            }
        }
        if app.startup {
            // Por si el programa cambió de carpeta.
            own_startup(true);
        }
        app.start_player();
        app.refresh_setup();
        app.tell_changes();
        crate::juego::watch(!app.account.game_off);
        app
    }

    pub fn theme(&self) -> usize {
        self.account.theme.min(THEMES.len() - 1)
    }

    /// Cuánto falta para el próximo cambio que no avisa nadie. Hace lo que ya tocaba.
    pub fn tick(&mut self) -> Duration {
        self.follow_intro();
        let now = Instant::now();
        if self.notice.as_ref().is_some_and(|n| n.1.elapsed() > self.notice_time()) {
            (self.notice, self.undo) = (None, None);
        }
        if self.big.as_ref().and_then(|b| b.closing).is_some_and(|c| c.elapsed() > CLOSING || self.account.calm) {
            self.big = None;
        }
        while let Some(i) = self.leaving.iter().position(|l| self.account.calm || l.1.elapsed() >= LEAVING) {
            let (list, _) = self.leaving.remove(i);
            self.forget_list(&list);
        }
        self.note_heard();
        if self.finder.as_ref().and_then(|f| f.due).is_some_and(|d| d <= now) {
            self.find();
        }
        if self.slow.is_none_or(|s| s.elapsed() >= Duration::from_secs(3)) {
            self.slow = Some(now);
            if self.step == 2 {
                self.archive = self.found_player().is_some();
            }
            if self.picker.is_some() {
                self.look_around();
            }
            if self.looks.is_some() {
                self.measure();
            }
            if self.now.playing && self.kept.elapsed() > Duration::from_secs(20) {
                self.keep();
            }
            if self.library.again.is_some_and(|a| a.elapsed() > Duration::from_secs(10)) {
                self.load_library();
            }
            if self.view.whole() && !self.view.tracks.is_empty() {
                self.fetch();
            }
            self.watch_updates();
            // Al prender la PC la red puede tardar más que Fluify.
            if self.tray && matches!(self.now.phase, Phase::Failed(_)) && self.kept.elapsed() > Duration::from_secs(30) {
                self.kept = now;
                self.setup_problem.clear();
                self.start_player();
            }
        }
        let calm = self.step == 0 && self.rail_menu.is_none() && self.order_menu.is_none() && self.looks.is_none() && self.finder.is_none() && self.menu.is_none() && self.denied.is_none() && self.list_menu.is_none() && self.ask.is_none() && self.picker.is_none() && self.tuner.is_none() && self.drag.is_none() && self.changes.is_none() && self.toast.is_none() && self.recap.is_none();
        let midnight = self.follow_season();
        let away = self.follow_away().min(self.tick_line());
        self.maybe_update(calm);
        if calm && self.now.playing && !self.account.ambient_off && !self.mini && !self.game.on && !self.tray
            && self.ambient.is_none() && self.touched.elapsed() > QUIET
        {
            self.ambient = Some(now);
        }
        let mut wait = if self.step == 2 || self.looks.is_some() || self.picker.is_some() || self.update.is_some() { 3000 } else { 60_000 };
        wait = wait.min(midnight.as_millis() as u64);
        wait = wait.min(away.as_millis() as u64 + 1).min(self.follow_words().as_millis() as u64 + 1).min(self.renew_fade().as_millis() as u64 + 1);
        if let Some(since) = self.updating {
            wait = wait.min(UPDATING.saturating_sub(since.elapsed()).as_millis() as u64 + 1);
        }
        if self.now.playing || self.ambient.is_some() {
            wait = wait.min(500);
        }
        if self.library.again.is_some() {
            wait = wait.min(5000);
        }
        if let Some(d) = self.finder.as_ref().and_then(|f| f.due) {
            wait = wait.min(d.saturating_duration_since(now).as_millis() as u64 + 1);
        }
        for (_, since) in &self.leaving {
            wait = wait.min((*since + LEAVING).saturating_duration_since(now).as_millis() as u64 + 1);
        }
        if let Some(n) = &self.notice {
            wait = wait.min(self.notice_time().saturating_sub(n.1.elapsed()).as_millis() as u64 + 1);
        }
        Duration::from_millis(wait)
    }

    /// El reproductor lee el crossfade al arrancar: si cambió, arranca de nuevo y sigue en el
    /// mismo punto. Espera a que se deje de mover la barra. Devuelve cuánto falta.
    fn renew_fade(&mut self) -> Duration {
        if self.back_to_play && self.now.phase == Phase::Ready {
            self.back_to_play = false;
            self.resume();
        }
        let quiet = self.follow_hush();
        let Some(since) = self.fade_changed else { return quiet };
        // Un cambio nuevo espera a que vuelva la música del anterior.
        if self.hush.is_some_and(|h| h.step != Step::Down) {
            return quiet;
        }
        if self.away.is_some() || self.is_own_playing() || self.now.phase != Phase::Ready || self.line.is_some() || self.expected.is_some() {
            return Duration::from_millis(500);
        }
        if since.elapsed() < FADE_CALM {
            return FADE_CALM - since.elapsed();
        }
        if self.now.playing {
            match self.hush {
                None => {
                    self.hush = Some(Hush::new(self.now.volume, Step::Down));
                    return Duration::from_millis(1);
                }
                Some(h) if !h.at(h.since.elapsed().as_secs_f32()).1 => return quiet,
                Some(_) => {}
            }
        }
        self.fade_changed = None;
        self.keep();
        // Arranca con el volumen de ahora, no con el de la vez pasada.
        self.account.volume = Some(self.hush.map_or(self.now.volume, |h| h.volume));
        if self.rest.is_none()
            && let Some(item) = &self.now.item
        {
            self.back_to_play = self.now.playing;
            let what = self.origin(&item.uri).starting(&item.uri);
            self.rest = Some(Last { track: crate::view::as_track(item), ms: self.now.position_ms(), what });
        }
        if let Some(h) = self.hush {
            self.lowered = Some(0);
            self.hush = self.back_to_play.then(|| Hush::new(h.volume, Step::Wait));
        }
        self.start_player();
        Duration::from_millis(100)
    }

    /// Lleva el volumen mientras el reproductor se reinicia. Devuelve cuándo mirar de nuevo.
    fn follow_hush(&mut self) -> Duration {
        /// Si la canción no vuelve, el volumen sí.
        const LONGEST: Duration = Duration::from_secs(10);
        let Some(h) = self.hush else { return Duration::from_secs(60) };
        if self.now.phase != Phase::Ready || self.away.is_some() {
            return Duration::from_millis(200);
        }
        let (volume, done) = h.at(h.since.elapsed().as_secs_f32());
        match h.step {
            Step::Wait => {
                if self.now.playing && self.expected.is_none() || h.since.elapsed() > LONGEST {
                    self.hush = Some(Hush::new(h.volume, Step::Up));
                }
            }
            // Los avisos de los pasos anteriores llegan un poco después.
            Step::Up if done && h.since.elapsed() > Duration::from_millis(1500) => self.hush = None,
            _ => {
                if self.lowered != Some(volume) {
                    self.lowered = Some(volume);
                    self.player.set("set_volume", "volume", volume);
                }
            }
        }
        if self.hush.is_none() {
            self.lowered = None;
        }
        Duration::from_millis(40)
    }

    pub fn close(mut self) {
        self.keep();
        self.diary.save(true);
        // Silenciada no se recuerda: la próxima vez arranca con el volumen de antes.
        let volume = self.muted.filter(|_| self.now.volume == 0).unwrap_or(self.now.volume);
        if self.now.phase == Phase::Ready && self.account.volume != Some(volume) {
            self.account.volume = Some(volume);
            let _ = self.account.save();
        }
        self.update_on_close();
        crate::ecualizador::close();
        // Al soltar el reproductor se cierra también Soloist.
        drop(self);
        std::thread::sleep(Duration::from_millis(150));
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::Home => self.show(Place::home()),
            Act::Likes => self.show(Place {
                source: Some(Source::Liked),
                title: tr("Me gusta").into(),
                ..Place::home()
            }),
            Act::Back => {
                if let Some(place) = self.history.pop() {
                    self.future.push(self.view.place.clone());
                    self.open(place);
                }
            }
            Act::Ahead => {
                if let Some(place) = self.future.pop() {
                    self.history.push(self.view.place.clone());
                    self.open(place);
                }
            }
            Act::Search => self.toggle_search(),
            Act::CloseSearch => self.close_search(),
            Act::AllResults => {
                let query = self.inputs[&Field::Search].text.trim().to_owned();
                self.remember_search();
                self.close_search();
                if !query.is_empty() {
                    self.show(Place {
                        title: tf!("Resultados de “{}”", query),
                        source: Some(Source::Search(query)),
                        ..Place::home()
                    });
                }
            }
            Act::Looks => {
                self.looks = if self.looks.is_some() { None } else { Some(Instant::now()) };
                self.tongues = None;
                self.measure();
            }
            Act::Theme(i) => {
                if i != self.theme() {
                    self.account.theme = i;
                    self.theme_change = Some((i, self.click));
                    self.save();
                }
            }
            Act::Layout(i) => {
                if i != self.account.layout {
                    self.account.layout = i;
                    self.layout_since = Instant::now();
                    self.save();
                }
            }
            Act::Fold => self.low = !self.low,
            Act::RailMenu => self.rail_menu = if self.rail_menu.is_some() { None } else { Some(Instant::now()) },
            Act::Rail(how) => {
                self.account.rail = how;
                self.rail_menu = None;
                self.save();
            }
            Act::Open(tile) => {
                self.remember_search();
                self.close_search();
                self.shrink();
                self.show(Place {
                    source: Some(Source::Item(tile.uri)),
                    title: tile.name,
                    note: tile.note,
                    cover: tile.cover,
                });
            }
            Act::PlayTile(uri) => self.play(Play::Context { uri, start: None }, None),
            Act::PlayAll => self.play_all(),
            Act::Mix => self.mix(),
            Act::Song(list, i, grow) => self.song(list, i, grow),
            Act::Enqueue(t) => {
                if self.enqueue(std::slice::from_ref(&t)) {
                    self.say(&tf!("{} va a la fila de reproducción", t.name));
                }
            }
            Act::Like(uri) => self.toggle_like(uri),
            Act::Keep(tile, on) => self.follow(tile, on),
            Act::MoreSongs => self.dig(),
            Act::Tongues => self.tongues = if self.tongues.is_some() { None } else { Some(Instant::now()) },
            Act::Queue(i) => self.leap(i),
            Act::Grow => self.grow(),
            Act::Shrink => self.shrink(),
            Act::Toggle => self.toggle(),
            Act::Next => self.skip(true),
            Act::Previous => self.skip(false),
            Act::Shuffle => self.set_shuffle(!self.now.shuffle),
            Act::Repeat => {
                self.now.repeat = match self.now.repeat {
                    Repeat::Off => Repeat::Context,
                    Repeat::Context => Repeat::Track,
                    Repeat::Track => Repeat::Off,
                };
                self.repeat_mode();
            }
            Act::Web(url) => sys::open(&url),
            Act::Focus(f) => {
                // Con el mouse, el cursor ya quedó donde se tocó.
                if self.focus != Some(f) {
                    self.focus = Some(f);
                    self.inputs.get_mut(&f).unwrap().go(isize::MAX, false, false);
                }
            }
            Act::LogIn => self.log_in(),
            Act::LogOut => self.log_out(),
            Act::Install => self.install(),
            Act::Later => {
                // Renovar antes de tiempo no apaga nada: el reproductor sigue andando.
                self.setup_hidden = !std::mem::take(&mut self.renewing);
                self.refresh_setup();
            }
            Act::SetUp => {
                self.setup_hidden = false;
                self.looks = None;
                self.renewing = self.now.phase == Phase::Ready;
                self.refresh_setup();
            }
            Act::CopyRedirect => {
                sys::copy(login::REDIRECT);
                self.copied = true;
            }
            Act::Nothing => {}
            Act::Stats(range) => {
                let place = Place {
                    source: Some(Source::Stats(range)),
                    title: tr("Estadísticas").into(),
                    note: if range == 3 { tr("Lo último que sonó en tu cuenta") } else { tr("Lo que más escuchas, según Spotify") }.into(),
                    ..Place::home()
                };
                // Pasar de un período a otro no suma pasos para volver.
                if matches!(self.view.place.source, Some(Source::Stats(_))) {
                    if place != self.view.place {
                        self.open(place);
                    }
                } else {
                    self.show(place);
                }
            }
            Act::Game => {
                self.looks = None;
                self.game.on = true;
                self.game.hidden = false;
            }
            Act::GameAuto => {
                self.account.game_off = !self.account.game_off;
                crate::juego::watch(!self.account.game_off);
                self.save();
            }
            Act::Ungame => self.game.on = false,
            Act::Menu(track, here) => {
                if !self.mini && self.step == 0 && !track.uri.is_empty() {
                    let remove = if here { self.editable_view() } else { None };
                    let tracks = if here && self.picked(&track) { self.chosen() } else { vec![track] };
                    self.menu = Some(Menu { tracks, since: Instant::now(), from: self.click, remove, lists: false });
                }
            }
            Act::MenuLists => {
                self.inputs.insert(Field::List, Input::default());
                self.focus = Some(Field::List);
                if let Some(menu) = &mut self.menu {
                    (menu.lists, menu.since) = (true, Instant::now());
                }
            }
            Act::MenuBack => {
                if let Some(menu) = &mut self.menu {
                    (menu.lists, menu.since) = (false, Instant::now());
                }
                self.refocus();
            }
            Act::MenuClose => self.close_menu(),
            Act::ListMenu(tile) => {
                if !self.mini && self.step == 0 {
                    self.ask_kept(&tile.uri);
                    self.list_menu = Some(ListMenu { tile, since: Instant::now(), from: self.click });
                }
            }
            Act::Ask(ask) => {
                self.close_search();
                let name = if let Ask::Rename(tile) = &ask { tile.name.as_str() } else { "" };
                self.inputs.insert(Field::List, Input::new(name));
                self.focus = matches!(ask, Ask::New(_) | Ask::Rename(_)).then_some(Field::List);
                self.ask = Some((ask, Instant::now()));
            }
            Act::Picture(tile) => self.choose(tile),
            Act::Crop(part) => {
                if let Some((Ask::Picture(_, photo), _)) = &mut self.ask
                    && let Some(new) = photo.framed(part)
                {
                    *photo = new;
                }
            }
            Act::Profile => {
                if self.view.place.source != Some(Source::Profile) {
                    // Al abrirlo se vuelve a pedir todo, por si algo cambió en Spotify.
                    if !self.library.busy {
                        self.load_library();
                    }
                    let place = self.own_place();
                    self.show(place);
                }
            }
            Act::Unfold(group) => {
                let open = &mut self.view.unfolded;
                match open.iter().position(|g| *g == group) {
                    Some(i) => drop(open.remove(i)),
                    None => open.push(group),
                }
            }
            Act::AskClose => self.close_ask(),
            Act::AskDone => self.answer(),
            Act::Pick(act) => {
                self.close_menu();
                self.act(*act);
            }
            Act::Edit(edit) => self.edit(edit),
            Act::Deny => self.denied = None,
            Act::CopyLink(uri) => {
                sys::copy(&api::web_link(&uri));
                self.say(tr("Enlace copiado"));
            }
            Act::Window(i) => self.window = Some(i),
            Act::Tab(i) => {
                if self.looks_tab != i {
                    self.looks_since = Instant::now();
                }
                (self.looks_tab, self.tongues) = (i, None);
            }
            Act::Mini => {
                self.mini = !self.mini;
                self.looks = None;
                self.touched = Instant::now();
            }
            Act::Explore => {
                self.show(Self::explore_place());
                self.gather_genres();
            }
            Act::Diary => self.show(Self::diary_place()),
            Act::DiaryRange(i) => {
                self.diary_range = i;
                self.picks.clear();
                self.fill_diary();
            }
            Act::DiaryPlay => {
                let today = hora::local().0;
                let all: Vec<Track> = self.diary.songs(today - 6, today).into_iter().take(50).map(|s| s.what.clone()).collect();
                let own = all.first().is_some_and(|t| !t.uri.starts_with("spotify:"));
                let all: Vec<Track> = all.into_iter().filter(|t| t.uri.starts_with("spotify:") != own).collect();
                if own {
                    self.play_own(all, 0);
                } else if let Some(first) = all.first().cloned() {
                    self.play(Play::Tracks(all.into_iter().map(|t| t.uri).collect()), Some(first));
                }
            }
            Act::DiaryOff => {
                self.account.diary_off = !self.account.diary_off;
                self.diary.save(true);
                self.save();
            }
            Act::DiaryClear => {
                // El primer clic pregunta; no hay cómo recuperarla.
                if !self.diary_sure() {
                    self.diary_asked = Some(Instant::now());
                    return;
                }
                self.diary_asked = None;
                self.diary = Default::default();
                crate::bitacora::Diary::forget();
                if self.view.place.source == Some(Source::Diary) {
                    self.fill_diary();
                }
                self.say(tr("Bitácora borrada"));
            }
            Act::Recap(day) => self.open_recap(day),
            Act::RecapStep(ahead) => self.recap_step(ahead),
            Act::RecapEnd => self.close_recap(),
            Act::Genre(nth) => self.show(self.genre_place(nth)),
            Act::News => self.show(Place { source: Some(Source::News), title: tr("Novedades").into(), note: tr("Lo último de los artistas que sigues").into(), ..Place::home() }),
            Act::Renew => {
                sys::open(player::DOWNLOAD_PAGE);
                (self.hushed.0, self.renewing, self.setup_hidden) = (true, true, false);
                self.refresh_setup();
            }
            Act::Hush => {
                if self.expiring().is_some() { self.hushed.0 = true } else { self.hushed.1 = true }
            }
            Act::UpdateNow => self.update_now(),
            Act::ClearSearch => {
                self.inputs.insert(Field::Search, Input::default());
                self.focus = Some(Field::Search);
                self.typed();
            }
            Act::DragTile(tile) => self.lift_tile(tile),
            Act::UpdateLook => self.look_updates(),
            Act::FindPlayer => self.pick_player(),
            Act::Shelf | Act::LineLift(_) | Act::LineDrop(_) | Act::LineRemove(_) | Act::Undo => self.act_line(act),
            Act::Pin(_) | Act::OrderMenu | Act::OrderBy(_) | Act::ListLift(_) | Act::ListBefore(_) => self.act_order(act),
            Act::Own | Act::OwnAdd(_) | Act::OwnRemove(_) => self.act_own(act),
            Act::ClearFilter => {
                self.inputs.insert(Field::Filter, Input::default());
                self.focus = None;
            }
            Act::Language(code) => {
                self.tongues = None;
                self.speak(code);
            }
            Act::Chime => {
                self.account.chime_off = !self.account.chime_off;
                self.save();
            }
            Act::Fade => {
                self.account.fade_off = !self.account.fade_off;
                self.fade_changed = Some(Instant::now());
                self.blend_own();
                self.save();
            }
            Act::Calm => {
                self.account.calm = !self.account.calm;
                self.save();
            }
            Act::Tuner => self.tuner = if self.tuner.is_some() { None } else { Some((Instant::now(), self.click)) },
            Act::Equal => {
                self.account.eq = !self.account.eq;
                self.equal_changed(true);
            }
            Act::Preset(bands) => {
                (self.account.eq, self.account.bands) = (true, bands);
                self.equal_changed(true);
            }
            Act::Mute => self.toggle_mute(),
            Act::Full => self.full = !self.full,
            Act::Recall(query) => {
                self.inputs.insert(Field::Search, Input::new(&query));
                self.focus = Some(Field::Search);
                self.typed();
                self.find();
            }
            Act::Unsearch(query) => {
                match query {
                    Some(query) => self.account.searched.retain(|q| *q != query),
                    None => self.account.searched.clear(),
                }
                if let Some(f) = &mut self.finder {
                    f.sel = 0;
                }
                self.focus = Some(Field::Search);
                self.save();
            }
            Act::Life => self.life_open = !self.life_open,
            Act::Changes => self.show_changes(),
            Act::ChangesClose => self.close_changes(),
            Act::UpdateAuto => {
                self.account.update_off = !self.account.update_off;
                self.checked = None;
                self.save();
            }
            Act::Devices | Act::SendTo(_) | Act::BringBack => self.act_device(act),
            Act::Drag(..) | Act::DropBefore(_) | Act::DropList(_) | Act::DropLiked | Act::DropNew | Act::LikeAll(..)
            | Act::EnqueueAll(_) | Act::PickMenu | Act::Unpick => self.act_drag(act),
            Act::Ambient => {
                self.looks = None;
                self.ambient = Some(Instant::now());
            }
            Act::AmbientAuto => {
                self.account.ambient_off = !self.account.ambient_off;
                self.save();
            }
            Act::Xmas => {
                self.account.xmas_off = !self.account.xmas_off;
                self.save();
            }
            Act::NewYear => {
                self.account.new_year_off = !self.account.new_year_off;
                self.save();
            }
            Act::Toast => self.start_toast(false),
            Act::Carol => self.start_toast(true),
            Act::Sort(column) => {
                self.picks.clear();
                self.sort_by(column);
            }
            Act::Remain => {
                self.account.remain = !self.account.remain;
                self.save();
            }
            Act::ToastEnd => self.end_toast(),
            Act::Waves => {
                self.account.waves_off = !self.account.waves_off;
                self.save();
            }
            Act::Words(on) => {
                self.account.words = on;
                self.save();
            }
            Act::WordsOff => {
                self.account.words_off = !self.account.words_off;
                self.save();
            }
            Act::SeekTo(ms) => {
                if let Some(long) = self.now.item.as_ref().map(|i| i.ms).filter(|long| *long > 0) {
                    self.seek((ms as f64 / long as f64) as f32);
                }
            }
            Act::Startup => {
                if own_startup(!self.startup) {
                    self.startup = !self.startup;
                } else {
                    self.say(if cfg!(windows) { tr("Windows no me dejó cambiarlo.") } else { tr("No me dejaron cambiarlo.") });
                }
            }
        }
    }

    // ---------- Cuenta y configuración ----------

    fn connect(&mut self, tokens: api::Tokens) {
        job(|| {
            crate::reserva::tidy();
            crate::letras::tidy();
        });
        let client_id = self.account.client_id.clone();
        self.api = Some(Arc::new(Api::new(client_id, tokens, |refresh| {
            let refresh = refresh.to_owned();
            post(move |app| {
                app.account.refresh_token = refresh;
                app.save();
            });
        })));
        // Tras pedir un permiso más, se vuelve a lo que se estaba mirando.
        let again = self.denied.is_some() || matches!(self.view.place.source, Some(Source::Stats(_) | Source::Profile | Source::News));
        let back = again.then(|| self.view.place.clone());
        self.open(back.unwrap_or_else(Place::home));
        self.load_library();
    }

    /// Cambia el idioma. Lo que ya se trajo tiene textos en el anterior: se pide de nuevo.
    fn speak(&mut self, code: &'static str) {
        self.account.language = code.into();
        crate::idioma::set(code);
        // Los avisos guardados quedaron en el idioma de antes.
        self.update_note.clear();
        self.lives.clear();
        self.save();
        self.history.clear();
        self.future.clear();
        self.seen.clear();
        self.open(Place::home());
        self.seen.clear();
        if self.api.is_some() {
            self.load_library();
        }
        self.measure();
    }

    pub fn save(&mut self) {
        if let Err(e) = self.account.save() {
            self.say(&tf!("No pude guardar tu cuenta: {}", e));
        }
    }

    fn log_in(&mut self) {
        let id = self.inputs[&Field::ClientId].text.trim().to_owned();
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            self.setup_problem =
                tr("Ese Client ID no parece completo: son 32 letras y números. Cópialo de nuevo.").into();
            return;
        }
        self.setup_problem.clear();
        self.logging_in = true;
        // Hilo propio: puede esperar varios minutos a que se complete en el navegador.
        std::thread::spawn(move || {
            let Some(result) = login::run(&id) else {
                return;
            };
            post(move |app| {
                app.logging_in = false;
                match result {
                    Ok(tokens) => {
                        app.account.client_id = id;
                        app.account.refresh_token.clone_from(&tokens.refresh);
                        app.save();
                        app.focus = None;
                        app.connect(tokens);
                        match app.denied.take() {
                            Some((edit, _)) => app.edit(edit),
                            None => app.greet(),
                        }
                    }
                    Err(e) if app.step == 0 => app.say(&e.to_string()),
                    Err(e) => app.setup_problem = e.to_string(),
                }
                app.refresh_setup();
            });
        });
    }

    fn greet(&self) {
        let Some(api) = self.api.clone() else { return };
        job(move || {
            if let Ok(who) = api.profile()
                && !who.name.is_empty()
            {
                post(move |app| app.say(&tf!("Hola, {}", who.name)));
            }
        });
    }

    fn log_out(&mut self) {
        self.api = None;
        self.seen.clear();
        self.account.refresh_token.clear();
        self.history.clear();
        self.future.clear();
        self.library = Library::default();
        self.painted.clear();
        self.faces.clear();
        self.broken.clear();
        self.account.searched.clear();
        self.account.joint.clear();
        self.sought_joint = false;
        self.leaving.clear();
        self.likes.clear();
        self.twins.forget();
        crate::gemelas::forget_file();
        self.asked.clear();
        (self.menu, self.denied) = (None, None);
        (self.away, self.picker, self.tuner, self.drag) = (None, None, None, None);
        self.around.clear();
        self.news = News::default();
        News::forget();
        crate::explorar::Covers::forget();
        crate::reserva::forget();
        crate::letras::forget();
        (self.looking, self.news_turn) = (None, self.news_turn + 1);
        (self.list_menu, self.ask) = (None, None);
        self.profile = api::Profile::default();
        self.looks = None;
        self.big = None;
        self.close_search();
        self.player.say("pause");
        (self.rest, self.source) = (None, None);
        Last::forget();
        self.view.ticket += 1;
        self.save();
        self.refresh_setup();
    }

    fn install(&mut self) {
        let key = self.inputs[&Field::Key].text.trim().to_owned();
        if self.installing {
            return;
        }
        if key.is_empty() {
            self.setup_problem = tr("Falta pegar la clave.").into();
            return;
        }
        let archive = self.found_player();
        if self.renewing && archive.is_none() {
            self.setup_problem = tr("Todavía no encuentro una versión más nueva en Descargas. Si está en otro lugar, toca Elegir carpeta.").into();
            return;
        }
        if archive.is_none() && !player::installed() {
            self.setup_problem = tr("Todavía no encuentro Soloist en Descargas. Si está en otro lugar, toca Elegir carpeta.").into();
            return;
        }
        self.account.soloist_key = key;
        self.save();
        self.focus = None;
        self.setup_problem.clear();
        let Some(archive) = archive else {
            // Sin descarga nueva: solo cambió la clave.
            self.start_player();
            self.refresh_setup();
            return;
        };
        self.installing = true;
        // Windows no deja reemplazar un programa abierto.
        self.player = new_player();
        self.refresh_setup();
        job(move || {
            std::thread::sleep(Duration::from_millis(500));
            let result = player::install(&archive);
            post(move |app| {
                app.installing = false;
                match result {
                    Ok(()) => {
                        (app.renewing, app.expires, app.chosen_player) = (false, None, None);
                        app.start_player();
                    }
                    Err(e) => app.setup_problem = e,
                }
                app.refresh_setup();
            });
        });
    }

    fn start_player(&mut self) {
        if player::installed() && !self.account.soloist_key.is_empty() {
            self.now.phase = Phase::Starting;
            let a = &self.account;
            let volume = if self.hush.is_some() { Some(0) } else { a.volume };
            self.player.start(a.soloist_key.clone(), volume, (!a.fade_off).then_some(a.fade));
        }
    }

    /// Paso de la configuración que corresponde mostrar. Cero es ninguno.
    pub fn refresh_setup(&mut self) {
        let before = self.step;
        self.step = if self.api.is_none() {
            1
        } else if self.installing {
            2
        } else if self.setup_hidden {
            0
        } else if self.renewing {
            2
        } else {
            match &self.now.phase {
                Phase::Ready => 0,
                Phase::Starting if before == 0 => 0,
                Phase::Pairing if before == 0 && self.may_be_linked() => 0,
                Phase::Starting | Phase::Pairing => 3,
                Phase::Missing => 2,
                Phase::Expired => {
                    self.setup_problem = tr("Esta versión de Soloist venció: Spotify las hace durar 90 días. Descarga la nueva y toca Continuar.").into();
                    2
                }
                Phase::Failed(why) => {
                    if self.setup_problem.is_empty() {
                        self.setup_problem = tf!("El reproductor no pudo arrancar. {}", why);
                    }
                    2
                }
            }
        };
        if self.step != before {
            self.focus = match self.step {
                1 => Some(Field::ClientId),
                2 => Some(Field::Key),
                _ => None,
            };
            if self.step == 2 {
                self.archive = self.found_player().is_some();
            }
        }
        if self.step != 0 {
            (self.mini, self.ambient) = (false, None);
        }
    }

    /// Sale del modo ambiente. Devuelve si estaba.
    pub fn wake(&mut self) -> bool {
        self.touched = Instant::now();
        let was = self.ambient.take().is_some();
        if was {
            self.layout_since = Instant::now();
        }
        was
    }

    /// Mueve la transparencia del vidrio o el tamaño de todo, de 0 a 1.
    pub fn adjust(&mut self, size: bool, at: f32, last: bool) {
        let at = at.clamp(0., 1.);
        if size {
            let v = (at * 12.).round() as i32 * 5 - 20;
            self.sizing = (!last).then_some(v);
            if last {
                self.account.size = v;
            }
        } else {
            let v = (at * 100.).round() as i32 - 50;
            // El medio se deja encontrar fácil.
            self.account.glass = if v.abs() < 4 { 0 } else { v };
        }
        if last {
            self.save();
        }
    }

    /// Si la sesión venció vuelve al inicio de sesión; si no, muestra el error.
    pub fn failed(&mut self, e: &api::Error) {
        if matches!(e, api::Error::LoggedOut) {
            self.log_out();
            self.setup_problem = e.to_string();
        } else {
            self.say(&e.to_string());
        }
    }

    pub fn say(&mut self, text: &str) {
        self.notice = Some((text.to_owned(), Instant::now()));
        self.undo = None;
    }

    fn measure(&mut self) {
        let mb = |bytes: u64| bytes / (1024 * 1024);
        let own = mb(sys::memory_of(std::process::id()));
        self.memory = if self.now.pid == 0 {
            tf!("Fluify usa {} MB de RAM", own)
        } else {
            let sound = mb(sys::memory_of(self.now.pid));
            tf!("{} MB de RAM, y {} MB el audio", own, sound)
        };
    }

    // ---------- Biografías ----------

    /// Pide la biografía del artista que se está viendo, si todavía no se pidió.
    fn ask_life(&mut self) {
        let Some(Source::Item(uri)) = &self.view.place.source else { return };
        let Some(("artist", artist)) = api::split(uri) else { return };
        if self.lives.contains_key(uri) {
            return;
        }
        let (uri, artist, language) = (uri.clone(), artist.to_owned(), crate::idioma::now());
        self.lives.insert(uri.clone(), None);
        // Hilo propio: Wikipedia no tiene por qué demorar a la música.
        std::thread::spawn(move || {
            let found = crate::biografia::find(&artist, language);
            post(move |app| {
                // Se cambió el idioma mientras llegaba.
                if crate::idioma::now() != language {
                    return;
                }
                match found {
                    Ok(life) => app.lives.insert(uri, Some(life)),
                    // Sin conexión se vuelve a pedir la próxima vez.
                    Err(()) => app.lives.remove(&uri),
                };
            });
        });
    }

    // ---------- Biblioteca ----------

    /// Una imagen no se pudo bajar: si es de una lista, se le arma otra.
    pub fn lost_cover(&mut self, url: String) {
        if self.library.lists.iter().any(|l| l.cover == url) && self.broken.insert(url) {
            self.face_lists();
        }
    }

    /// Les busca imagen a las listas que no tienen.
    fn face_lists(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let bare: Vec<String> = self.library.lists.iter()
            .filter(|l| l.uri.starts_with("spotify:playlist:") && (l.cover.is_empty() || self.broken.contains(&l.cover)))
            .filter(|l| !self.faces.contains_key(&l.uri))
            .map(|l| l.uri.clone())
            .collect();
        if bare.is_empty() {
            return;
        }
        self.faces.extend(bare.iter().map(|uri| (uri.clone(), None)));
        // Hilo propio: son varios pedidos por lista.
        std::thread::spawn(move || {
            for uri in bare {
                let Some(face) = api.face(&uri) else { continue };
                post(move |app| app.put_face(uri, face));
            }
        });
    }

    fn put_face(&mut self, uri: String, face: String) {
        let bare = |cover: &str| cover.is_empty() || self.broken.contains(cover);
        for tile in self.library.lists.iter_mut().filter(|l| l.uri == uri && bare(&l.cover)) {
            tile.cover.clone_from(&face);
        }
        let source = Some(Source::Item(uri.clone()));
        let places = self.history.iter_mut().chain(&mut self.future).chain([&mut self.view.place]);
        for place in places.filter(|p| p.source == source && bare(&p.cover)) {
            place.cover.clone_from(&face);
        }
        self.faces.insert(uri, Some(face));
    }

    fn load_library(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.library.busy = true;
        self.library.again = None;
        job(move || {
            let recent = api.page(&Source::Recent, 0);
            post(move |app| match recent {
                Ok(page) => {
                    app.library.recent = albums_of(&page.tracks);
                    app.merge_played(page.played);
                }
                Err(api::Error::Net) => {
                    app.library.again = Some(Instant::now());
                    if !app.tray {
                        app.failed(&api::Error::Net);
                    }
                }
                Err(e) => app.failed(&e),
            });
        });
        let api = self.api.clone().unwrap();
        job(move || {
            if let Ok(who) = api.profile() {
                post(move |app| app.known(who));
            }
            let lists = api.page(&Source::Playlists, 0);
            let albums = api.page(&Source::Albums, 0);
            let liked = api.page(&Source::Liked, 0);
            post(move |app| {
                let lists = lists.map(|page| app.repaint(page));
                let l = &mut app.library;
                l.busy = false;
                l.ready = !matches!(liked, Err(api::Error::Net));
                if let Ok(page) = lists {
                    (l.lists, l.more[0]) = (page.tiles, page.next);
                    l.first.clear();
                    app.arrange_lists();
                }
                let l = &mut app.library;
                if let Ok(page) = albums {
                    (l.albums, l.more[1]) = (page.tiles, page.next);
                }
                if let Ok(page) = liked {
                    for t in &page.tracks {
                        app.twins.learn(t);
                        app.love(&t.uri, true);
                    }
                    app.library.liked.clone_from(&page.tracks);
                    app.read_likes(page.tracks, page.total);
                }
                app.rest_of_lists();
            });
        });
    }

    /// Para ordenarlas hacen falta todas: las que faltan se piden enseguida.
    fn rest_of_lists(&mut self) {
        self.face_lists();
        self.find_joint();
        if self.library.more[0].is_some() {
            self.more_library();
        }
    }

    fn known(&mut self, who: api::Profile) {
        self.profile = who;
        self.find_joint();
        let place = self.own_place();
        for old in self.history.iter_mut().chain(&mut self.future).chain([&mut self.view.place]).filter(|p| p.source == place.source) {
            old.clone_from(&place);
        }
    }

    /// Conserva las imágenes recién cambiadas si Spotify todavía manda la anterior.
    fn repaint(&self, mut page: Page) -> Page {
        for tile in &mut page.tiles {
            if let Some((url, at)) = self.painted.get(&tile.uri)
                && at.elapsed() < Duration::from_secs(600)
            {
                tile.cover.clone_from(url);
            }
            if let Some(Some(face)) = self.faces.get(&tile.uri)
                && (tile.cover.is_empty() || self.broken.contains(&tile.cover))
            {
                tile.cover.clone_from(face);
            }
        }
        page
    }

    /// La página del perfil.
    fn own_place(&self) -> Place {
        let name = if self.profile.name.is_empty() { tr("Tu perfil") } else { &self.profile.name };
        Place {
            source: Some(Source::Profile),
            title: name.to_owned(),
            note: tr("Tu perfil de Spotify").into(),
            cover: self.profile.photo.clone(),
        }
    }

    /// Todavía faltan listas por traer.
    pub fn library_pending(&self) -> bool {
        self.library.busy || self.library.more[0].is_some()
    }

    /// El riel llegó al final: trae más listas o más álbumes.
    pub fn more_library(&mut self) {
        if self.library.busy {
            return;
        }
        let (Some(api), Some(which)) = (self.api.clone(), self.library.more.iter().position(Option::is_some)) else {
            return;
        };
        let offset = self.library.more[which].unwrap();
        self.library.busy = true;
        job(move || {
            let result = api.page([&Source::Playlists, &Source::Albums][which], offset);
            post(move |app| {
                let page = app.repaint(result.unwrap_or_default());
                let l = &mut app.library;
                l.busy = false;
                l.more[which] = page.next;
                if which == 0 {
                    l.lists.extend(page.tiles);
                    app.arrange_lists();
                    app.rest_of_lists();
                } else {
                    l.albums.extend(page.tiles);
                }
            });
        });
    }

    pub fn show(&mut self, place: Place) {
        if place == self.view.place {
            return;
        }
        self.future.clear();
        self.history.push(self.view.place.clone());
        if self.history.len() > 30 {
            self.history.remove(0);
        }
        self.open(place);
    }

    fn open(&mut self, place: Place) {
        self.picks.clear();
        let ticket = self.view.ticket + 1;
        let found = self.seen.iter().position(|v| v.place.source == place.source).map(|i| self.seen.remove(i));
        let back = found.is_some();
        let new = match found {
            // El nombre o la imagen pudieron cambiar; la foto de un artista la trajo su página.
            Some(old) => {
                let cover = old.about.as_ref().map(|a| a.photo.clone()).filter(|p| !p.is_empty()).unwrap_or(place.cover);
                View { place: Place { cover, ..place }, loading: false, since: Instant::now(), ticket, ..old }
            }
            None => View::new(place, ticket),
        };
        let old = std::mem::replace(&mut self.view, new);
        if self.view.place.source == Some(Source::Diary) {
            self.fill_diary();
        }
        if old.worth() && old.place.source != self.view.place.source {
            self.seen.push(old);
            // Con canciones sueltas ocupa poco, pero no hace falta guardar todo.
            while self.seen.len() > 16 || self.seen.iter().map(|v| v.tracks.len()).sum::<usize>() > 20_000 {
                self.seen.remove(0);
            }
        }
        self.life_open = false;
        self.ask_life();
        if let Some(Source::Item(uri)) = self.view.place.source.clone() {
            self.ask_kept(&uri);
        }
        if self.view.place.source == Some(Source::News) {
            self.open_news();
        }
        self.refresh_own();
        self.inputs.insert(Field::Filter, Input::default());
        if self.focus == Some(Field::Filter) {
            self.focus = None;
        }
        if back {
            self.look_again();
        }
        if !back || self.view.whole() {
            self.fetch();
        }
    }

    /// Lo que se ve ya estaba cargado: mira sin molestar si cambió en Spotify.
    fn look_again(&mut self) {
        let (Some(api), Some(source)) = (self.api.clone(), self.view.place.source.clone()) else { return };
        let old = self.view.born.elapsed() > STALE;
        let list = self.view.whole() && !matches!(&source, Source::Item(uri) if uri.starts_with("spotify:album:"));
        if !list && !old {
            return;
        }
        let ticket = self.view.ticket;
        let (total, whole) = (self.view.total, self.view.next.is_none());
        let first: Vec<(usize, String)> = self.view.tracks.iter().take_while(|t| t.pos < 50).map(|t| (t.pos, t.uri.clone())).collect();
        job(move || {
            let Ok(mut all) = api.page(&source, 0) else { return };
            let same = all.total == total && all.tracks.iter().map(|t| (t.pos, &t.uri)).eq(first.iter().map(|f| (f.0, &f.1)));
            if same && !old {
                return;
            }
            // Estaba entera: se cambia entera, para no perder el lugar.
            while let Some(from) = all.next.filter(|_| whole) {
                let Ok(more) = api.page(&source, from) else { return };
                all.tracks.extend(more.tracks);
                all.tiles.extend(more.tiles);
                all.next = more.next.filter(|n| *n > from);
            }
            post(move |app| {
                if app.view.ticket != ticket || app.editing > 0 {
                    return;
                }
                app.picks.clear();
                let v = &mut app.view;
                (v.ticket, v.loading, v.born) = (ticket + 1, false, Instant::now());
                v.tracks.clear();
                v.tiles.clear();
                v.groups.clear();
                app.arrived(Ok(all));
            });
        });
    }

    /// Lo que se está buscando en la lista. Vacío si nada.
    pub fn filter(&self) -> &str {
        self.inputs[&Field::Filter].text.trim()
    }

    /// Lugares de las canciones a la vista, si se está buscando o se ordenaron por una columna.
    pub fn sifted(&self) -> Option<Rc<Vec<usize>>> {
        let (query, sort) = (self.filter(), self.sorting());
        if query.is_empty() && sort.is_none() || !self.searchable() {
            return None;
        }
        let all = &self.view.tracks;
        let mut old = self.sifted.borrow_mut();
        if old.query != query || old.sort != sort || old.ticket != self.view.ticket || old.count != all.len() {
            let mut rows = if query.is_empty() { (0..all.len()).collect() } else { busca::sift(all, query) };
            if let Some(sort) = sort {
                crate::columnas::arrange(all, &mut rows, sort);
            }
            *old = Sifted { query: query.to_owned(), sort, ticket: self.view.ticket, count: all.len(), rows: Rc::new(rows) };
        }
        Some(old.rows.clone())
    }

    /// Lo que se está viendo es una lista de canciones donde se puede buscar.
    pub fn searchable(&self) -> bool {
        let source = self.view.whole() || matches!(self.view.place.source, Some(Source::Own | Source::Stats(_)));
        source && !self.view.tracks.is_empty()
    }

    /// Una lista cambió sin estar a la vista: la próxima vez se pide de nuevo.
    fn outdated(&mut self, list: &str) {
        self.seen.retain(|v| !matches!(&v.place.source, Some(Source::Item(uri)) if uri == list));
    }

    /// Trae la página siguiente de lo que se está viendo.
    pub fn fetch(&mut self) {
        let (Some(api), Some(source), Some(offset), false) =
            (self.api.clone(), self.view.place.source.clone(), self.view.next, self.view.loading)
        else {
            return;
        };
        // Con un cambio a mitad de camino, los lugares de las canciones no son los de antes.
        if self.editing > 0 || self.view.rest.is_some_and(|r| r.elapsed() < Duration::from_secs(15)) {
            return;
        }
        self.view.loading = true;
        let (ticket, title) = (self.view.ticket, self.view.place.title.clone());
        job(move || {
            if let Source::Item(uri) = &source {
                api.call_it(uri, &title);
            }
            let result = api.page(&source, offset);
            post(move |app| {
                if app.view.ticket == ticket {
                    app.arrived(result);
                }
            });
        });
    }

    fn arrived(&mut self, result: Result<Page, api::Error>) {
        self.view.loading = false;
        match result {
            Ok(page) => {
                if self.view.place.source == Some(Source::Liked) {
                    for t in &page.tracks {
                        self.twins.learn(t);
                        self.love(&t.uri, true);
                    }
                } else {
                    page.tracks.iter().for_each(|t| self.twins.learn(t));
                    self.ask_likes(&page.tracks);
                }
                self.view.rest = None;
                self.view.next = page.next;
                self.view.total = page.total;
                self.view.groups.extend(page.groups);
                self.view.partial |= page.partial;
                if let Some(about) = page.about {
                    // Desde el menú de una canción se llega con la tapa del disco.
                    if !about.photo.is_empty() {
                        self.view.place.cover.clone_from(&about.photo);
                    }
                    self.view.about = Some(about);
                }
                let known: HashSet<String> = self.view.tiles.iter().map(|t| t.uri.clone()).collect();
                self.view.tiles.extend(page.tiles.into_iter().filter(|t| !known.contains(&t.uri)));
                let first = self.view.tracks.len();
                self.view.tracks.extend(page.tracks.into_iter().enumerate().map(|(i, t)| Track { mark: first + i, ..t }));
                if self.view.whole() {
                    self.fetch();
                }
                if std::mem::take(&mut self.view.digging) {
                    self.dig();
                }
            }
            Err(e) => {
                self.view.digging = false;
                if self.view.whole() && !self.view.tracks.is_empty() && !matches!(e, api::Error::LoggedOut) {
                    // Lo que ya llegó sirve igual. Lo que falta se pide en un rato.
                    self.view.rest = Some(Instant::now());
                    return;
                }
                self.view.next = None;
                if matches!((&self.view.place.source, &e), (Some(Source::Stats(0..=2)), api::Error::Status(401 | 403, _))) {
                    self.view.problem = permission();
                    return;
                }
                let private = matches!(&self.view.place.source, Some(Source::Item(uri)) if uri.starts_with("spotify:playlist:"))
                    && matches!(e, api::Error::Status(403 | 404, _));
                if private && self.view.tracks.is_empty() {
                    self.view.problem = tr("Spotify no deja ver las canciones de esta playlist desde otras apps, pero puedes escucharla con Reproducir.").into();
                    return;
                }
                if self.view.tracks.is_empty() && self.view.tiles.is_empty() {
                    self.view.problem = e.to_string();
                }
                self.failed(&e);
            }
        }
    }

    /// Suma las canciones de los discos que siguen, de a pocos para no gastar pedidos.
    fn dig(&mut self) {
        let (Some(api), Some(Source::Item(artist)), false) = (self.api.clone(), self.view.place.source.clone(), self.view.digging) else { return };
        let v = &mut self.view;
        let albums: Vec<String> = v.tiles.iter().skip(v.dug).take(DIG).map(|t| t.uri.clone()).collect();
        if albums.is_empty() {
            // Primero hace falta saber qué otros discos tiene.
            v.digging = v.next.is_some();
            return self.fetch();
        }
        v.digging = true;
        let ticket = v.ticket;
        job(move || {
            let (tracks, problem) = api.songs_in(&artist, &albums);
            post(move |app| {
                if app.view.ticket != ticket {
                    return;
                }
                app.view.digging = false;
                let v = &mut app.view;
                // La misma canción suele estar en un sencillo y en un álbum.
                let same = |t: &Track| (t.name.to_lowercase(), t.artists.clone());
                let mut known: HashSet<_> = v.tracks.iter().map(same).collect();
                let first = v.tracks.len();
                let new: Vec<Track> = tracks.into_iter().filter(|t| known.insert(same(t))).enumerate().map(|(i, t)| Track { mark: first + i, ..t }).collect();
                new.iter().for_each(|t| app.twins.learn(t));
                app.ask_likes(&new);
                let none = new.is_empty();
                app.view.tracks.extend(new);
                match problem {
                    Some(e) => app.failed(&e),
                    None => {
                        app.view.dug += albums.len();
                        if none && app.more_songs() {
                            app.dig();
                        }
                    }
                }
            });
        });
    }

    /// Quedan discos del artista donde buscar canciones.
    pub fn more_songs(&self) -> bool {
        self.view.dug < self.view.tiles.len() || self.view.next.is_some()
    }

    /// Vuelve a pedir la lista, si es la que se está viendo.
    fn reload(&mut self, list: &str) {
        if self.view.place.source == Some(Source::Item(list.to_owned())) {
            self.open(self.view.place.clone());
        }
    }

    // ---------- Novedades ----------

    fn open_news(&mut self) {
        self.view.groups = self.news.groups(hora::now());
        let Some(api) = self.api.clone().filter(|_| self.looking.is_none()) else { return };
        self.looking = Some((0, 0));
        self.news_turn += 1;
        let turn = self.news_turn;
        let mut news = self.news.clone();
        // Hilo propio: con muchos artistas tarda unos minutos.
        std::thread::spawn(move || {
            let going = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let result = news.refresh(&api, |news, done, all| {
                let (news, on) = (news.clone(), going.clone());
                post(move |app| {
                    if app.news_turn == turn {
                        app.looking = Some((done, all));
                        app.show_news(news);
                    } else {
                        on.store(false, std::sync::atomic::Ordering::Relaxed);
                    }
                });
                going.load(std::sync::atomic::Ordering::Relaxed)
            });
            post(move |app| {
                if app.news_turn != turn {
                    return;
                }
                app.looking = None;
                app.show_news(news);
                app.unseen = *result.as_ref().unwrap_or(&0);
                let here = app.view.place.source == Some(Source::News);
                match result {
                    Err(e) if here && e.lacks_permission() => app.view.partial = true,
                    Err(e) if here => app.view.problem = e.to_string(),
                    _ => {}
                }
            });
        });
    }

    fn show_news(&mut self, news: News) {
        self.news = news;
        if self.view.place.source == Some(Source::News) {
            self.view.groups = self.news.groups(hora::now());
        }
    }

    // ---------- Vencimiento del reproductor ----------

    fn learn_expiry(&self) {
        job(|| {
            let expires = player::expires();
            post(move |app| app.expires = expires);
        });
    }

    /// Días que le quedan al reproductor, si son pocos y todavía no se cerró el aviso.
    pub fn expiring(&self) -> Option<i64> {
        self.expires.map(hora::days_to).filter(|d| *d <= EARLY && !self.hushed.0)
    }

    /// El Soloist que se puede instalar. Al renovar no sirve uno viejo.
    fn found_player(&self) -> Option<PathBuf> {
        if let Some(chosen) = self.chosen_player.as_ref().filter(|p| p.exists()) {
            return Some(chosen.clone());
        }
        if self.renewing { player::find_newer() } else { player::find_download() }
    }

    /// Pide la carpeta donde está Soloist y busca adentro.
    fn pick_player(&mut self) {
        if self.installing || std::mem::replace(&mut self.choosing, true) {
            return;
        }
        std::thread::spawn(|| {
            let near = sys::usual_folders().into_iter().next().unwrap_or_default().join("soloist");
            let folder = sys::choose_folder(&near, tr("¿En qué carpeta está Soloist?"));
            let found = folder.map(|f| player::find_in(&f));
            post(move |app| {
                app.choosing = false;
                match found {
                    Some(Some(path)) => {
                        app.setup_problem.clear();
                        (app.chosen_player, app.archive) = (Some(path), true);
                    }
                    Some(None) => app.setup_problem = if cfg!(windows) {
                        tr("En esa carpeta no está Soloist. Elige la que tiene soloist.exe, o el zip que descargaste de Spotify.")
                    } else {
                        tr("En esa carpeta no está Soloist. Elige la que tiene el archivo que descargaste de Spotify.")
                    }.into(),
                    None => {}
                }
            });
        });
    }

    // ---------- Versiones nuevas de Fluify ----------

    /// Lo pidió quien usa la app: vale aunque se haya buscado recién.
    fn look_updates(&mut self) {
        if !self.checking {
            self.checked = None;
            self.ask_updates();
        }
    }

    /// Pregunta al abrir, y después cada doce horas si sigue abierto.
    fn watch_updates(&mut self) {
        // Sin internet se prueba de nuevo enseguida.
        let every = Duration::from_secs(if self.failed_check { 300 } else { 12 * 3600 });
        let due = self.checked.is_none_or(|c| c.elapsed() > every);
        if !self.account.update_off && due {
            self.ask_updates();
        }
    }

    fn ask_updates(&mut self) {
        if self.update.is_some() || self.checking {
            return;
        }
        (self.checked, self.checking) = (Some(Instant::now()), true);
        self.failed_check = false;
        self.update_note = tr("Buscando una versión nueva…").into();
        // Hilo propio: bajar el instalador puede tardar.
        std::thread::spawn(|| {
            let found = actualizar::check();
            if let Ok(Some(release)) = &found {
                let version = release.version.clone();
                post(move |app| app.update_note = tf!("Descargando la {}…", version));
            }
            let ready = found.map(|r| r.map(|r| (actualizar::download(&r), r)));
            post(move |app| {
                app.checking = false;
                app.failed_check = !matches!(ready, Ok(None) | Ok(Some((Some(_), _))));
                app.update_note = match &ready {
                    Ok(None) => tr("Es la última").into(),
                    Ok(Some((Some(_), r))) => tf!("La {} está lista para instalar", r.version),
                    _ => tr("No pude buscar una versión nueva").into(),
                };
                if matches!(ready, Ok(None)) {
                    // Ya no hace falta el instalador de la versión que está andando.
                    let _ = std::fs::remove_dir_all(actualizar::folder());
                }
                if let Ok(Some((Some(path), release))) = ready {
                    app.update = Some((release, path));
                }
            });
        });
    }

    /// Recién abierto y sin música, la versión nueva se instala sola.
    fn maybe_update(&mut self, calm: bool) {
        if self.updating.is_some_and(|u| u.elapsed() >= UPDATING) {
            if !self.quit {
                self.launch_update(self.tray, false);
            }
            // Si salió bien, la pantalla queda puesta hasta que se cierra la ventana.
            if !self.quit {
                self.updating = None;
            }
            return;
        }
        let Some((release, _)) = &self.update else { return };
        let early = self.opened.elapsed() < Duration::from_secs(60) && self.history.is_empty() && self.finder.is_none();
        // En la configuración, mientras no se haya empezado a completar.
        let same = |field: Field, kept: &str| self.inputs[&field].text == kept;
        let fresh = !self.logging_in && !self.installing && !self.choosing && self.chosen_player.is_none()
            && match self.step {
                1 => same(Field::ClientId, &self.account.client_id),
                2 => same(Field::Key, &self.account.soloist_key),
                _ => false,
            };
        let free = calm && self.focus.is_none() || fresh && !self.renewing;
        if free && self.updating.is_none() && !self.now.playing && self.away.is_none()
            && (early || self.tray) && self.big.is_none() && !self.game.on && !self.mini
            && release.version != self.account.tried && crate::instalador::installed_copy()
        {
            self.updating = Some(Instant::now());
        }
    }

    fn update_now(&mut self) {
        if crate::instalador::installed_copy() {
            self.updating = Some(Instant::now());
        } else if cfg!(windows) {
            self.launch_update(false, false);
        } else {
            sys::open(&format!("{}/releases/latest", actualizar::page()));
        }
    }

    /// Abre el instalador ya bajado y cierra Fluify para que lo reemplace.
    fn launch_update(&mut self, hidden: bool, closing: bool) {
        let Some((release, path)) = self.update.take() else { return };
        self.account.tried.clone_from(&release.version);
        self.save();
        if !actualizar::intact(&path, &release) {
            return self.say(tr("El instalador quedó incompleto. Fluify lo vuelve a descargar la próxima vez."));
        }
        #[cfg(windows)]
        let done = {
            let mut program = std::process::Command::new(path);
            program.arg(format!("{}{}", crate::instalador::AFTER, std::process::id()));
            if crate::instalador::installed_copy() {
                program.arg(crate::instalador::UPDATE);
                if closing {
                    program.arg(crate::instalador::STAY_CLOSED);
                } else if hidden {
                    program.arg(sys::HIDDEN);
                }
            }
            program.spawn().map(drop)
        };
        #[cfg(not(windows))]
        let done = crate::instalador::replace(&path, !closing, hidden);
        match done {
            Ok(()) => self.quit = true,
            Err(e) => self.say(&tf!("No pude abrir el instalador: {}", e)),
        }
    }

    /// Si había música, la versión nueva se instala al cerrar.
    fn update_on_close(&mut self) {
        let wanted = self.update.as_ref().is_some_and(|(r, _)| r.version != self.account.tried);
        if wanted && !self.quit && !self.account.update_off && crate::instalador::installed_copy() {
            self.launch_update(false, true);
        }
    }

    fn close_ask(&mut self) {
        self.ask = None;
        self.refocus();
    }

    /// Se aceptó el cuadro de las listas.
    fn answer(&mut self) {
        let name: String = self.inputs[&Field::List].text.trim().chars().take(100).collect();
        let edit = match &self.ask {
            Some((Ask::Drop(tile), _)) => Edit::Drop { list: tile.uri.clone(), name: tile.name.clone() },
            Some((Ask::Picture(tile, photo), _)) if is_own(&tile.uri) => {
                let (uri, photo) = (tile.uri.clone(), photo.clone());
                self.close_ask();
                return self.paint_own(&uri, &photo);
            }
            Some((Ask::Picture(tile, photo), _)) => Edit::Picture { list: tile.uri.clone(), name: tile.name.clone(), photo: photo.clone() },
            // Sin nombre no se cierra: falta escribirlo.
            Some(_) if name.is_empty() => return,
            Some((Ask::New(tracks), _)) => Edit::Create { tracks: tracks.clone(), name },
            Some((Ask::Rename(tile), _)) if tile.name == name => return self.close_ask(),
            Some((Ask::Rename(tile), _)) => Edit::Rename { list: tile.uri.clone(), name },
            None => return,
        };
        self.close_ask();
        self.edit(edit);
    }

    fn close_menu(&mut self) {
        self.list_menu = None;
        if self.menu.take().is_some_and(|m| m.lists) {
            self.refocus();
        }
    }

    /// Al cerrar un menú se sigue escribiendo en el buscador, si está abierto.
    fn refocus(&mut self) {
        self.focus = self.finder.is_some().then_some(Field::Search);
    }

    // ---------- Listas ----------

    /// Pide una imagen con el explorador de Windows y muestra cómo queda.
    fn choose(&mut self, tile: Tile) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        // Hilo propio: el explorador puede quedar abierto un buen rato.
        std::thread::spawn(move || {
            let photo = sys::choose_image().map(|path| Photo::open(&path));
            post(move |app| {
                app.choosing = false;
                match photo {
                    Some(Some(photo)) => app.act(Act::Ask(Ask::Picture(tile, photo))),
                    Some(None) => app.say(tr("No pude abrir esa imagen. Prueba con otra, en JPG o PNG.")),
                    None => {}
                }
            });
        });
    }

    pub fn edit(&mut self, mut edit: Edit) {
        if let Edit::Keep { tile, on } = edit {
            return self.follow(tile, on);
        }
        let Some(api) = self.api.clone() else { return };
        if let Edit::Add { tracks, list, name, old: None } = edit {
            return self.add_new(tracks, list, name);
        }
        // Spotify saca todas las veces que está cada una, no solo la que se tocó: para poder
        // deshacerlo hay que saber dónde estaban, también en lo que falta traer de la lista.
        let mut from = None;
        if let Edit::Remove { tracks, list, .. } = &mut edit {
            let here = self.view.place.source == Some(Source::Item(list.clone()));
            from = if here { self.view.next } else { Some(0) };
            if here {
                let gone = |t: &&Track| tracks.iter().any(|o| o.uri == t.uri);
                let all: Vec<Track> = self.view.tracks.iter().filter(gone).cloned().collect();
                *tracks = all;
            }
        }
        let uris = |tracks: &[Track]| tracks.iter().map(|t| t.uri.clone()).collect::<Vec<_>>();
        // Lo que estaba en camino se vuelve a pedir después: el cambio corre los lugares.
        self.editing += 1;
        self.view.ticket += 1;
        self.view.loading = false;
        serial(move || {
            let result = match &mut edit {
                Edit::Add { tracks, list, .. } => api.add_to_list(list, &uris(tracks)).map(|()| None),
                Edit::Remove { tracks, list, .. } => api.take_out(list, tracks, from).map(|()| None),
                Edit::Restore { tracks, list, .. } => api.put_back(list, tracks).map(|()| None),
                Edit::Order { list, moves, .. } => api.move_in_list(list, moves).map(|()| None),
                Edit::Create { name, .. } => api.create_list(name).map(Some),
                Edit::Rename { list, name } => api.rename_list(list, name).map(|()| None),
                Edit::Picture { list, photo, .. } => api.picture(list, &photo.jpeg).map(|()| None),
                Edit::Drop { list, .. } => api.drop_list(list).map(|()| None),
                Edit::Keep { tile, on } => api.keep(&tile.uri, *on).map(|()| None),
            };
            post(move |app| {
                app.editing -= 1;
                match result {
                Ok(new) => app.edited(edit, new),
                Err(e) => {
                    let mut edit = edit;
                    if let Edit::Order { list, seen, .. } = &mut edit {
                        // No quedó en Spotify: se vuelve a ver el orden de verdad.
                        *seen = false;
                        app.reload(list);
                    }
                    let shut = matches!(e, api::Error::Status(403, _)) && !e.lacks_permission();
                    if let (true, Edit::Add { name, list, .. }) = (shut, &edit)
                        && !app.library.lists.iter().any(|l| l.uri == *list && app.own(l))
                    {
                        app.say(&tf!("Spotify solo deja agregar canciones a {} desde su app", name));
                    } else if e.lacks_permission() {
                        app.denied = Some((edit, Instant::now()));
                    } else {
                        app.failed(&e);
                    }
                }
                }
                if app.view.whole() || app.view.tracks.is_empty() {
                    app.fetch();
                }
            });
        });
    }

    /// Spotify ya hizo el cambio: se ve sin volver a pedir la lista.
    fn edited(&mut self, edit: Edit, new: Option<Tile>) {
        let here = |app: &Self, uri: &str| app.view.place.source == Some(Source::Item(uri.to_owned()));
        if let Edit::Add { list, .. } | Edit::Remove { list, .. } | Edit::Restore { list, .. } | Edit::Order { list, .. } | Edit::Drop { list, .. } = &edit {
            self.outdated(list);
        }
        match edit {
            Edit::Create { tracks, name } => {
                let Some(mut tile) = new else { return };
                let list = tile.uri.clone();
                if let Some(track) = tracks.first() {
                    tile.cover.clone_from(&track.cover);
                }
                self.library.lists.insert(0, tile.clone());
                self.arrange_lists();
                // Hay una más adelante de las que faltan traer.
                if let Some(next) = &mut self.library.more[0] {
                    *next += 1;
                }
                if tracks.is_empty() {
                    self.say(&tf!("Creaste {}", name));
                    self.act(Act::Open(tile));
                } else {
                    self.edit(Edit::Add { tracks, list, name, old: Some(Vec::new()) });
                }
            }
            Edit::Rename { list, name } => {
                self.say(&tf!("Ahora se llama {}", name));
                if let Some(tile) = self.library.lists.iter_mut().find(|l| l.uri == list) {
                    tile.name.clone_from(&name);
                }
                let source = Some(Source::Item(list));
                for place in self.history.iter_mut().chain(&mut self.future).chain([&mut self.view.place]).filter(|p| p.source == source) {
                    place.title.clone_from(&name);
                }
            }
            Edit::Picture { list, name, photo } => {
                self.say(&tf!("Cambiaste la imagen de {}", name));
                self.painted.insert(list.clone(), (photo.url.clone(), Instant::now()));
                if let Some(tile) = self.library.lists.iter_mut().find(|l| l.uri == list) {
                    tile.cover.clone_from(&photo.url);
                }
                let source = Some(Source::Item(list));
                for place in self.history.iter_mut().chain(&mut self.future).chain([&mut self.view.place]).filter(|p| p.source == source) {
                    place.cover.clone_from(&photo.url);
                }
            }
            Edit::Drop { list, name } => {
                self.say(&tf!("{} ya no está en tu biblioteca", name));
                let source = Some(Source::Item(list.clone()));
                // Si se la estaba mirando, primero se vuelve al inicio.
                let open = self.view.place.source == source;
                let start = Instant::now() + Duration::from_millis(if open { 500 } else { 0 });
                self.leaving.push((list, start));
                self.history.retain(|p| p.source != source);
                self.future.retain(|p| p.source != source);
                if self.view.place.source == source {
                    self.history.clear();
        self.future.clear();
                    self.open(Place::home());
                }
            }
            Edit::Add { tracks, list, name, old } => {
                self.note_inside(&list, &tracks, true);
                let text = match &tracks[..] {
                    [one] => tf!("{} se agregó a {}", one.name, name),
                    all => tf!("{} canciones se agregaron a {}", all.len(), name),
                };
                match old.unwrap_or_default() {
                    old if old.is_empty() => self.say(&text),
                    old => {
                        let rest = if old.len() == 1 { tr("1 ya estaba").to_owned() } else { tf!("{} ya estaban", old.len()) };
                        self.say_undo(&format!("{}, {}", text, rest), Undo::Again { tracks: old, list: list.clone(), name });
                    }
                }
                if here(self, &list) && self.view.next.is_some() {
                    // Van al final, en lo que falta traer.
                    self.view.total += tracks.len();
                } else if here(self, &list) {
                    for track in tracks {
                        self.view.tracks.push(Track { pos: self.view.total, mark: usize::MAX - self.view.total, at: 0, added: hora::now(), ..track });
                        self.view.total += 1;
                    }
                }
            }
            Edit::Order { list, seen, .. } => {
                if !seen {
                    self.reload(&list);
                }
            }
            Edit::Restore { tracks, list, name } => {
                self.note_inside(&list, &tracks, true);
                self.say(&match &tracks[..] {
                    [one] => tf!("{} volvió a {}", one.name, name),
                    all if all.iter().all(|t| t.uri == all[0].uri) => tf!("{} volvió a {}", all[0].name, name),
                    all => tf!("{} canciones volvieron a {}", all.len(), name),
                });
                if here(self, &list) {
                    for back in tracks {
                        self.view.total += 1;
                        if self.view.next.is_some_and(|n| back.pos > n) {
                            // Está en lo que falta traer.
                            continue;
                        }
                        for t in self.view.tracks.iter_mut().filter(|t| t.pos >= back.pos) {
                            t.pos += 1;
                        }
                        self.view.next = self.view.next.map(|n| n + 1);
                        self.view.tracks.push(back);
                    }
                    self.view.tracks.sort_by_key(|t| t.pos);
                    self.settled = Some(Instant::now());
                }
            }
            Edit::Keep { .. } => {}
            Edit::Remove { tracks, .. } if tracks.is_empty() => {}
            Edit::Remove { tracks, list, name } => {
                self.note_inside(&list, &tracks, false);
                let text = match &tracks[..] {
                    [one] => tf!("{} se quitó de {}", one.name, name),
                    all if all.iter().all(|t| t.uri == all[0].uri) => tf!("{} se quitó de {}", all[0].name, name),
                    all => tf!("{} canciones se quitaron de {}", all.len(), name),
                };
                self.say_undo(&text, Undo::List { list: list.clone(), name, tracks: tracks.clone() });
                if here(self, &list) {
                    self.picks.clear();
                    let mut gone = 0;
                    self.view.tracks.retain_mut(|t| {
                        let out = tracks.iter().any(|o| o.uri == t.uri);
                        gone += usize::from(out);
                        t.pos = t.pos.saturating_sub(gone);
                        !out
                    });
                    self.view.total = self.view.total.saturating_sub(tracks.len());
                    self.settled = Some(Instant::now());
                    self.view.next = self.view.next.map(|n| n.saturating_sub(gone));
                }
            }
        }
    }

    /// La lista borrada terminó de irse: las demás ocupan su lugar.
    fn forget_list(&mut self, list: &str) {
        let before = self.library.lists.len();
        self.library.lists.retain(|l| l.uri != list);
        let gone = before - self.library.lists.len();
        if let Some(next) = &mut self.library.more[0] {
            *next = next.saturating_sub(gone);
        }
        if gone > 0 {
            self.settled = Some(Instant::now());
        }
    }

    /// Enter: la primera lista que coincide, o una nueva con ese nombre.
    fn enter_list(&mut self) {
        let Some(menu) = &self.menu else { return };
        let name = self.inputs[&Field::List].text.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let edit = match self.list_named(&name).or_else(|| self.lists_like().first().copied()) {
            Some(list) => self.adding(menu, list),
            None => Edit::Create { tracks: menu.tracks.clone(), name },
        };
        self.act(Act::Pick(Box::new(Act::Edit(edit))));
    }

    // ---------- Me gusta ----------

    fn ask_likes(&mut self, tracks: &[Track]) {
        let uris: Vec<String> = tracks
            .iter()
            .filter(|t| t.uri.starts_with("spotify:track:") && !self.likes.contains_key(&t.uri))
            .filter(|t| self.asked.insert(t.uri.clone()))
            .map(|t| t.uri.clone())
            .collect();
        let Some(api) = self.api.clone().filter(|_| !uris.is_empty()) else {
            return;
        };
        job(move || {
            let result = api.are_liked(&uris);
            post(move |app| {
                for (i, uri) in uris.into_iter().enumerate() {
                    app.asked.remove(&uri);
                    if let Ok(liked) = &result {
                        app.love(&uri, liked[i]);
                    }
                }
            });
        });
    }

    fn toggle_like(&mut self, uri: String) {
        let Some(api) = self.api.clone().filter(|_| !uri.is_empty()) else {
            return;
        };
        // Las que hay que sacar son las que están guardadas, que pueden tener otro código.
        let loved = self.loved_as(&uri);
        let liked = loved.is_empty();
        let uris = if liked { vec![uri] } else { loved };
        for uri in &uris {
            self.love(uri, liked);
        }
        if !liked {
            let tracks = uris.iter().map(|uri| Track { uri: uri.clone(), ..Track::default() }).collect();
            self.say_undo(tr("Salió de Me gusta"), Undo::Likes(tracks));
        }
        job(move || {
            let result = api.set_liked(&uris, liked);
            post(move |app| match result {
                Ok(()) => app.refresh_liked(),
                Err(e) => {
                    for uri in uris {
                        app.love(&uri, !liked);
                    }
                    app.failed(&e);
                }
            });
        });
    }

    /// Pregunta si se sigue a ese artista o está guardado ese álbum.
    fn ask_kept(&mut self, uri: &str) {
        let Some(api) = self.api.clone().filter(|_| keepable(uri)) else { return };
        if self.library.albums.iter().any(|a| a.uri == uri) {
            self.likes.insert(uri.to_owned(), true);
        }
        if self.likes.contains_key(uri) || !self.asked.insert(uri.to_owned()) {
            return;
        }
        let uri = uri.to_owned();
        job(move || {
            let result = api.are_liked(std::slice::from_ref(&uri));
            post(move |app| {
                // Si mientras tanto se tocó el botón, vale lo que se eligió.
                if app.asked.remove(&uri) && let Ok(kept) = result {
                    app.likes.entry(uri).or_insert(kept[0]);
                }
            });
        });
    }

    /// Sigue a un artista o guarda un álbum, o deja de hacerlo.
    pub fn follow(&mut self, tile: Tile, on: bool) {
        let Some(api) = self.api.clone() else { return };
        self.likes.insert(tile.uri.clone(), on);
        serial(move || {
            let result = api.keep(&tile.uri, on);
            post(move |app| match result {
                Ok(()) => app.kept(tile, on),
                Err(e) => {
                    app.likes.insert(tile.uri.clone(), !on);
                    if e.lacks_permission() {
                        app.denied = Some((Edit::Keep { tile, on }, Instant::now()));
                    } else {
                        app.failed(&e);
                    }
                }
            });
        });
    }

    fn kept(&mut self, tile: Tile, on: bool) {
        let artist = tile.uri.starts_with("spotify:artist:");
        // Lo que ya se había visto quedó viejo.
        let old = if artist { Source::Profile } else { Source::Albums };
        self.seen.retain(|v| v.place.source.as_ref() != Some(&old));
        let text = match (artist, on) {
            (true, true) => tf!("Ahora sigues a {}", tile.name),
            (true, false) => tf!("Dejaste de seguir a {}", tile.name),
            (false, true) => tf!("Guardaste {} en tu biblioteca", tile.name),
            (false, false) => tf!("{} ya no está en tu biblioteca", tile.name),
        };
        if !artist {
            let l = &mut self.library;
            let before = l.albums.len();
            l.albums.retain(|a| a.uri != tile.uri);
            let gone = before - l.albums.len();
            if on {
                l.albums.insert(0, tile.clone());
            }
            if let Some(next) = &mut l.more[1] {
                *next = (*next + usize::from(on)).saturating_sub(gone);
            }
        }
        if on { self.say(&text) } else { self.say_undo(&text, Undo::Keep(tile)) }
        if self.view.place.source.as_ref() == Some(&old) {
            self.open(self.view.place.clone());
        }
    }

    /// Las primeras de Me gusta, que se ven en el inicio.
    pub fn refresh_liked(&mut self) {
        let Some(api) = self.api.clone() else { return };
        job(move || {
            if let Ok(page) = api.page(&Source::Liked, 0) {
                post(move |app| app.library.liked = page.tracks);
            }
        });
    }

    // ---------- Buscador ----------

    pub fn toggle_search(&mut self) {
        if self.finder.is_some() {
            return self.close_search();
        }
        if self.step != 0 || self.mini {
            return;
        }
        self.inputs.insert(Field::Search, Input::default());
        self.looks = None;
        self.menu = None;
        (self.list_menu, self.ask) = (None, None);
        self.focus = Some(Field::Search);
        self.finder = Some(Finder {
            since: Instant::now(),
            page: Page::default(),
            shown: String::new(),
            sel: 0,
            busy: false,
            due: None,
            ticket: 0,
        });
    }

    fn close_search(&mut self) {
        if self.finder.take().is_some() {
            self.focus = None;
        }
    }

    /// Cambió lo escrito. Espera a que se termine de escribir, para no gastar pedidos.
    pub fn typed(&mut self) {
        let query = self.inputs[&Field::Search].text.trim().to_owned();
        let Some(f) = &mut self.finder else { return };
        if query.is_empty() {
            (f.page, f.busy, f.due, f.sel) = (Page::default(), false, None, 0);
            f.shown.clear();
            f.ticket += 1;
        } else if query != f.shown {
            f.busy = true;
            f.due = Some(Instant::now() + Duration::from_millis(350));
        }
    }

    fn find(&mut self) {
        let query = self.inputs[&Field::Search].text.trim().to_owned();
        let (Some(f), Some(api)) = (&mut self.finder, self.api.clone()) else {
            return;
        };
        f.due = None;
        f.ticket += 1;
        let ticket = f.ticket;
        job(move || {
            let result = api.page(&Source::Search(query.clone()), 0);
            post(move |app| {
                let Some(f) = app.finder.as_mut().filter(|f| f.ticket == ticket) else {
                    return;
                };
                (f.busy, f.sel, f.shown) = (f.due.is_some(), 0, query);
                match result {
                    Ok(page) => f.page = page,
                    Err(e) => app.failed(&e),
                }
            });
        });
    }

    /// Anota lo que se buscó, cuando sirvió para algo.
    fn remember_search(&mut self) {
        if self.finder.is_none() {
            return;
        }
        let query = self.inputs[&Field::Search].text.trim().to_owned();
        if query.chars().count() < 2 {
            return;
        }
        let same = crate::busca::plain(&query);
        self.account.searched.retain(|q| crate::busca::plain(q) != same);
        self.account.searched.insert(0, query);
        self.account.searched.truncate(SEARCHES);
        self.save();
    }

    /// Lo buscado antes, que se ofrece mientras no se escribe nada.
    pub fn searched(&self) -> &[String] {
        if self.inputs[&Field::Search].text.trim().is_empty() { &self.account.searched } else { &[] }
    }

    /// Filas que muestra el buscador: canciones y después el resto.
    pub fn found(&self) -> (usize, usize) {
        self.finder.as_ref().map_or((0, 0), |f| {
            let songs = f.page.tracks.len().min(5);
            (songs, f.page.tiles.len().min(8 - songs))
        })
    }

    pub fn search_key(&mut self, step: isize) {
        let (songs, tiles) = self.found();
        let count = (songs + tiles).max(self.searched().len()) as isize;
        if let Some(f) = self.finder.as_mut().filter(|_| count > 0) {
            f.sel = (f.sel as isize + step).rem_euclid(count) as usize;
        }
    }

    pub fn search_enter(&mut self) {
        let songs = self.found().0;
        let Some(f) = &self.finder else { return };
        if let Some(query) = self.searched().get(f.sel).cloned() {
            return self.act(Act::Recall(query));
        }
        if f.sel < songs {
            self.song(List::Found, f.sel, false);
        } else if let Some(tile) = f.page.tiles.get(f.sel - songs) {
            self.act(Act::Open(tile.clone()));
        }
    }

    // ---------- Reproducción ----------

    /// Se puede reproducir. Si no, lo dice.
    pub fn ready(&mut self) -> bool {
        if self.away.is_some() {
            return true;
        }
        if self.now.phase != Phase::Ready {
            self.say(tr("Primero hay que configurar el reproductor."));
        }
        self.now.phase == Phase::Ready
    }

    pub fn toggle(&mut self) {
        if self.is_own_playing() {
            return self.toggle_own();
        }
        if self.now.item.is_some() && self.ready() {
            if self.rest.is_some() {
                return self.resume();
            }
            if !self.now.playing && self.line_waits() {
                let at = self.now.position_ms();
                return self.send_line(false, at);
            }
            self.order(if self.now.playing { "pause" } else { "play" });
        }
    }

    pub fn skip(&mut self, ahead: bool) {
        self.aim = None;
        if self.is_own_playing() {
            return self.skip_own(ahead);
        }
        if self.now.phase == Phase::Ready || self.away.is_some() {
            self.ahead = ahead;
            if let Some(rest) = &mut self.rest {
                rest.ms = 0;
                self.skip_after = ahead;
                return self.resume();
            }
            if self.line_waits() {
                return self.send_line(ahead, 0);
            }
            self.order(if ahead { "skip_next" } else { "skip_prev" });
        }
    }

    pub fn seek(&mut self, at: f32) {
        self.aim = None;
        let ms = self.now.item.as_ref().map_or(0, |i| i.ms);
        if ms > 0 && self.is_own_playing() {
            let to = (f64::from(at.clamp(0., 0.999)) * ms as f64) as u64;
            self.now.jump(to);
            return self.seek_own(to);
        }
        if ms > 0 && (self.now.phase == Phase::Ready || self.away.is_some()) {
            let to = (f64::from(at.clamp(0., 0.999)) * ms as f64) as u64;
            match &mut self.rest {
                Some(rest) => rest.ms = to,
                None => self.seek_to(to),
            }
            self.now.jump(to);
        }
    }

    /// Al arrastrar se mandan pocos avisos; el último (`last`) siempre.
    pub fn volume(&mut self, at: f32, last: bool) {
        let v = (at.clamp(0., 1.) * 100.).round() as u8;
        if self.is_own_playing() {
            self.volume_own(v);
            // Soloist queda igual, para cuando vuelva Spotify.
            if last && self.now.phase == Phase::Ready {
                self.player.set("set_volume", "volume", v);
            }
            return;
        }
        if self.away.is_some() {
            self.now.volume = v;
            // Otro dispositivo tarda más: solo se manda al soltar.
            if last {
                self.tell_away("PUT", format!("volume?volume_percent={v}"));
            }
        } else if let Some(h) = &mut self.hush {
            // La música está por volver, y vuelve con este.
            h.volume = v;
            self.now.volume = v;
        } else if self.now.phase == Phase::Ready && (last || v != self.now.volume) {
            self.now.volume = v;
            if last || self.volume_sent.elapsed() > Duration::from_millis(60) {
                self.volume_sent = Instant::now();
                self.player.set("set_volume", "volume", v);
            }
        }
    }

    /// Silencia, o vuelve al volumen que había.
    pub fn toggle_mute(&mut self) {
        let to = if self.now.volume > 0 {
            self.muted = Some(self.now.volume);
            0
        } else {
            self.muted.take().or(self.account.volume).filter(|v| *v > 0).unwrap_or(40)
        };
        self.volume(f32::from(to) / 100., true);
    }

    /// Segundos del crossfade, con la barra de Sonido.
    pub fn fade_to(&mut self, at: f32, last: bool) {
        self.account.fade = (1. + at.clamp(0., 1.) * 11.).round() as u8;
        self.fade_changed = Some(Instant::now());
        if last {
            self.blend_own();
            self.save();
        }
    }

    /// Una banda del ecualizador, de 0 abajo a 1 arriba.
    pub fn band_to(&mut self, i: u8, up: f32, last: bool) {
        let most = f32::from(crate::store::BAND);
        let gain = ((up.clamp(0., 1.) * 2. - 1.) * most).round() as i8;
        let band = &mut self.account.bands[usize::from(i).min(5)];
        let changed = std::mem::replace(band, gain) != gain;
        if changed || !self.account.eq {
            self.account.eq = true;
            self.equal_changed(last);
        } else if last {
            self.save();
        }
    }

    fn equal_changed(&mut self, save: bool) {
        self.tune();
        if save {
            self.save();
        }
    }

    /// Le pasa al ecualizador lo elegido y de dónde sale el sonido.
    fn tune(&self) {
        crate::ecualizador::set(self.account.eq, self.account.bands, self.now.pid);
    }

    /// Hasta que llegue esa canción se ignoran los avisos de otras.
    pub fn expect(&mut self, uri: String, since: Instant) {
        self.expected = Some((uri, since, 0));
    }

    /// Mezcla propia: junta canciones de toda la lista y las ordena con `mezcla`.
    fn mix(&mut self) {
        if self.view.place.source == Some(Source::Own) {
            let mut all = self.view.tracks.clone();
            crate::propias::mingle(&mut all);
            return self.play_own(all, 0);
        }
        let (Some(source), Some(api)) = (self.view.place.source.clone(), self.api.clone()) else {
            return;
        };
        if self.mixing || !self.ready() {
            return;
        }
        self.mixing = true;
        self.clicked_play += 1;
        let turn = self.clicked_play;
        let mut heard: HashSet<String> =
            self.heard.iter().filter(|(_, at)| hora::today(**at)).map(|(uri, _)| uri.clone()).collect();
        let whole = matches!(source, Source::Liked | Source::Item(_)) && !crate::view::is_artist(self) && self.view.next.is_some();
        let known = self.view.tracks.clone();
        let mixed = source.clone();
        job(move || {
            let tracks = if whole { api.sample(&source).unwrap_or(known) } else { known };
            // Lo que sonó hoy en el teléfono o en otra PC también cuenta.
            if let Ok(page) = api.page(&Source::Stats(3), 0) {
                heard.extend(page.tracks.into_iter().filter(|t| hora::today(t.at)).map(|t| t.uri));
            }
            let (tracks, left_out) = mezcla::arrange(tracks, &heard, BATCH);
            post(move |app| {
                app.mixing = false;
                if app.clicked_play != turn {
                    return;
                }
                if tracks.is_empty() {
                    // Spotify no deja ver esta lista: queda su propio aleatorio.
                    app.set_shuffle(true);
                    app.play_all();
                    return;
                }
                app.set_shuffle(false);
                let first = tracks.first().cloned();
                app.play(Play::Tracks(tracks.into_iter().map(|t| t.uri).collect()), first);
                if let Source::Item(uri) = &mixed {
                    app.note_played(uri);
                }
                app.say(&match left_out {
                    0 => tr("Mezcla sin repetir artista seguido").to_owned(),
                    1 => tr("Mezcla lista. Dejé fuera una que ya sonó hoy").to_owned(),
                    n => tf!("Mezcla lista. Dejé fuera {} que ya sonaron hoy", n),
                });
            });
        });
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.now.shuffle = on;
        if self.is_own_playing() {
            if on {
                self.mix_own();
            }
            return;
        }
        match self.away {
            Some(_) => self.tell_away("PUT", format!("shuffle?state={on}")),
            None => self.player.set("set_shuffle", "enabled", on),
        }
    }

    fn play_all(&mut self) {
        if let Some(first) = self.sifted().filter(|_| self.sorting().is_some()).and_then(|rows| rows.first().copied()) {
            return self.song(List::View, first, false);
        }
        match &self.view.place.source {
            Some(Source::Item(uri)) if !uri.starts_with("spotify:artist:") => {
                let uri = uri.clone();
                self.play(Play::Context { uri, start: None }, None);
            }
            _ => self.song(List::View, 0, false),
        }
    }

    fn song(&mut self, list: List, i: usize, grow: bool) {
        if list == List::View && self.pick(i) {
            return;
        }
        let tracks = match list {
            List::View => &self.view.tracks,
            List::Liked => &self.library.liked,
            List::Found => match &self.finder {
                Some(f) => &f.page.tracks,
                None => return,
            },
            List::Now => return,
        };
        let Some(chosen) = tracks.get(i).cloned() else {
            return;
        };
        // Ordenada por una columna, suena en el orden que se ve.
        let sorted = if list == List::View { self.sorted_tracks() } else { None };
        let by_column = sorted.is_some();
        let tracks = sorted.unwrap_or_else(|| tracks.clone());
        let i = if by_column { tracks.iter().position(|t| (&t.uri, t.mark) == (&chosen.uri, chosen.mark)).unwrap_or(0) } else { i };
        let what = match (&self.view.place.source, list) {
            // De un artista se ven algunas canciones: siguen esas.
            (Some(Source::Item(uri)), List::View) if !by_column && !uri.starts_with("spotify:artist:") => {
                Play::Context { uri: uri.clone(), start: Some(chosen.uri.clone()) }
            }
            _ => Play::Tracks(tracks[i..].iter().filter(|t| !is_own(&t.uri)).take(BATCH).map(|t| t.uri.clone()).collect()),
        };
        if list == List::Found {
            self.remember_search();
        }
        self.close_search();
        if is_own(&chosen.uri) {
            let all: Vec<Track> = tracks[i..].iter().filter(|t| is_own(&t.uri)).cloned().collect();
            self.play_own(all, 0);
            if grow {
                self.grow();
            }
            return;
        }
        self.play(what, Some(chosen));
        if let (true, Some(Source::Item(uri))) = (by_column, self.view.place.source.clone()) {
            self.note_played(&uri);
        }
        if grow && (self.now.phase == Phase::Ready || self.away.is_some()) {
            self.grow();
        }
    }

    /// `first` se muestra enseguida, sin esperar a que el reproductor lo confirme.
    fn play(&mut self, what: Play, first: Option<Track>) {
        self.skip_after = false;
        self.leapt = Some(Instant::now());
        self.landing = None;
        self.line = None;
        self.tail.clear();
        self.play_from(what, first, 0);
    }

    /// Si ya se tocó Borrar hace un momento.
    pub fn diary_sure(&self) -> bool {
        self.diary_asked.is_some_and(|a| a.elapsed().as_secs() < 5)
    }

    /// Anota en la Bitácora lo que está sonando en esta PC.
    fn note_heard(&mut self) {
        let item = self.now.item.as_ref().filter(|_| self.now.playing && self.away.is_none() && self.expected.is_none() && self.rest.is_none() && !self.account.diary_off);
        let track = item.map(crate::view::as_track);
        let at = self.now.position_ms();
        self.diary.follow(track.as_ref().map(|t| (t, at)));
        if self.view.place.source == Some(Source::Diary) {
            self.gather_photos();
        }
    }

    /// Lo que se ve es lo de la vez pasada: todavía no sonó nada.
    pub fn resting(&self) -> bool {
        self.rest.is_some()
    }

    /// Sigue con lo de la vez pasada.
    pub fn resume(&mut self) {
        if let Some(last) = self.rest.take() {
            self.heard.insert(last.track.uri.clone(), hora::now());
            self.play_from(last.what, Some(last.track), last.ms);
        }
    }

    /// De dónde sale lo que suena, para retomarlo.
    fn origin(&self, uri: &str) -> Play {
        crate::ultimo::origin(self.source.as_ref(), self.now.context.as_deref(), uri)
    }

    /// Anota lo que suena, para poder seguir otro día.
    pub fn keep(&mut self) {
        self.kept = Instant::now();
        if self.is_own_playing() {
            return;
        }
        if let Some(rest) = &self.rest {
            return rest.save();
        }
        if self.away.is_some() {
            return;
        }
        if let (Some(item), None, Phase::Ready) = (&self.now.item, &self.expected, &self.now.phase) {
            let track = crate::view::as_track(item);
            let what = self.origin(&item.uri);
            Last { track, ms: self.now.position_ms(), what }.save();
        }
    }

    pub fn play_from(&mut self, what: Play, first: Option<Track>, from: u64) {
        if !self.ready() {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.leave_own();
        if let Play::Context { uri, .. } = &what {
            self.note_played(&uri.clone());
        }
        self.ahead = true;
        self.expected = first.as_ref().map(|t| (t.uri.clone(), Instant::now(), from));
        self.aim = self.expected.clone().filter(|_| from > LATE);
        self.rest = None;
        self.source = Some(what.clone());
        self.choose_songs(&what);
        if let Some(away) = &self.away {
            let id = away.device.id.clone();
            if let Some(t) = first {
                self.show_item(Some(item_of(t)));
                self.now.place(from, true);
            }
            self.expected = None;
            self.do_away(move |api| api.play(&id, &what, from));
            return;
        }
        if let Some(t) = first {
            self.show_item(Some(item_of(t)));
            self.now.jump(from);
        }
        self.player.say("activate");
        self.clicked_play += 1;
        let (turn, known) = (self.clicked_play, self.device.clone());
        job(move || {
            let result = play_on_device(&api, known, &what, from);
            post(move |app| match result {
                Ok(device) => {
                    app.device = Some(device);
                    if app.clicked_play == turn && std::mem::take(&mut app.skip_after) {
                        app.expected = None;
                        app.player.say("skip_next");
                    }
                }
                // Si mientras tanto se eligió otra cosa, este fallo ya no importa.
                Err(_) if app.clicked_play != turn => {}
                Err(e) => {
                    app.device = None;
                    if matches!(e, api::Error::LoggedOut) {
                        app.failed(&e);
                    } else if let Some(uri) = what.fallback() {
                        // La Web API falló, pero Soloist puede empezar por su cuenta.
                        app.player.set("play", "uri", uri);
                    }
                }
            });
        });
    }

    /// De dónde sale lo que suena.
    pub fn playing_from(&self) -> Option<&Play> {
        self.source.as_ref()
    }

    fn player_changed(&mut self, mut now: Now) {
        if let Some(item) = &mut now.item {
            if self.twins.restore(item) {
                // También la portada y el álbum de la que se eligió.
                let seen = self.seen.iter().flat_map(|v| &v.tracks);
                let known = self.view.tracks.iter().chain(&self.library.liked).chain(seen).find(|t| t.uri == item.uri);
                if let Some(t) = known {
                    *item = item_of(t.clone());
                }
            }
        }
        if now.context != self.now.context {
            self.now.context.clone_from(&now.context);
        }
        if self.own_holds(&now) || self.away_holds(&now) {
            return;
        }
        let item = now.item.clone();
        let before = std::mem::replace(&mut self.now, now);
        if let Some(h) = self.hush {
            self.now.volume = h.volume;
        }
        if before.pid != self.now.pid || before.phase != self.now.phase {
            self.tune();
        }
        let uri = item.as_ref().map_or("", |i| i.uri.as_str());
        self.reach(uri);
        // Un aviso de lo anterior no debe pisar lo que se acaba de elegir.
        let stale = self.expected.as_ref().is_some_and(|e| e.0 != uri && e.1.elapsed() < Duration::from_secs(5));
        self.now.item = before.item.clone();
        // Al abrir, el reproductor no tiene nada, o recuerda la canción pero no su lista ni por dónde
        // iba: hasta que algo suene, queda a la vista lo de la vez pasada.
        let paused = !self.now.playing;
        if let Some(rest) = self.rest.as_ref().filter(|r| item.is_none() || paused && !r.alone(uri)) {
            self.now.jump(rest.ms);
        } else if stale {
            self.now.jump(self.expected.as_ref().map_or(0, |e| e.2));
        } else {
            self.rest = None;
            let other = self.expected.take().is_some() || item.as_ref().map(|i| &i.uri) != self.now.item.as_ref().map(|i| &i.uri);
            self.show_item(item);
            if other || before.playing && !self.now.playing {
                self.keep();
            }
        }
        if !stale {
            self.landing = None;
        }
        if let Some(rest) = &self.landing {
            self.now.queue.clone_from(rest);
        } else {
            self.whole_line(before.queue);
            self.hold_line();
        }
        self.complete_line();
        if before.phase != self.now.phase {
            self.unlinked = (self.now.phase == Phase::Pairing).then(Instant::now);
            if self.now.phase == Phase::Ready {
                self.setup_hidden = false;
                self.setup_problem.clear();
                self.player.say("get_queue");
                if self.expires.is_none() {
                    self.learn_expiry();
                }
            }
            self.refresh_setup();
        }
    }

    /// Soloist, recién abierto, puede arrancar desde el principio una canción que se pidió por la
    /// mitad: en ese caso se la lleva a donde iba.
    fn reach(&mut self, uri: &str) {
        let Some((wanted, since, from)) = &self.aim else { return };
        if since.elapsed() > Duration::from_secs(8) || self.away.is_some() {
            self.aim = None;
        } else if self.now.playing && wanted == uri && self.now.position_ms() + LATE < *from {
            let to = from + since.elapsed().as_millis().min(1500) as u64 / 2;
            self.aim = None;
            self.player.set("seek", "position_ms", to);
            self.now.jump(to);
        }
    }

    pub fn show_item(&mut self, mut new: Option<player::Item>) {
        if let Some(new) = &mut new {
            new.ms = self.twins.length(&new.uri, new.ms);
        }
        if new == self.now.item {
            return;
        }
        let old = std::mem::replace(&mut self.now.item, new);
        let (was, is) = (old.unwrap_or_default(), self.now.item.clone().unwrap_or_default());
        if was.uri != is.uri {
            // Con la pantalla grande recién abierta manda su propia animación.
            let opening = self.big.as_ref().is_some_and(|b| b.since.elapsed() < Duration::from_millis(1200));
            if !was.cover.is_empty() && !opening {
                self.swap = Some(Swap { since: Instant::now(), old: was.cover, ahead: self.ahead });
            }
            self.ahead = true;
            if !is.uri.is_empty() {
                self.heard.insert(is.uri.clone(), hora::now());
                let track = crate::view::as_track(&is);
                self.twins.guess(&track);
                self.ask_likes(&[track]);
            } else {
                self.big = None;
            }
        }
    }

    fn grow(&mut self) {
        if self.now.item.is_some() {
            self.looks = None;
            self.swap = None;
            self.big = Some(Big { since: Instant::now(), from: self.click, closing: None });
        }
    }

    pub fn shrink(&mut self) {
        if let Some(b) = self.big.as_mut().filter(|b| b.closing.is_none()) {
            b.closing = Some(Instant::now());
        }
    }

    // ---------- Teclado ----------

    /// Ctrl + F: buscar en la lista que se está viendo.
    pub fn look_here(&mut self) -> bool {
        let free = self.step == 0 && !self.mini && self.big.is_none() && self.finder.is_none() && self.ask.is_none() && self.searchable();
        if free {
            self.focus = Some(Field::Filter);
            self.inputs.get_mut(&Field::Filter).unwrap().choose_all();
        }
        free
    }

    /// Hay algo abierto encima de la página.
    pub fn covered(&self) -> bool {
        self.rail_menu.is_some() || self.order_menu.is_some() || self.changes.is_some() || self.denied.is_some() || self.ask.is_some() || self.menu.is_some() || self.list_menu.is_some()
            || self.finder.is_some() || self.picker.is_some() || self.tuner.is_some() || self.looks.is_some() || self.big.as_ref().is_some_and(|b| b.closing.is_none())
    }

    /// Los botones laterales del mouse: primero cierra lo que esté abierto, y después vuelve.
    pub fn retreat(&mut self) {
        if self.covered() {
            self.escape();
        } else if self.step == 0 && !self.mini {
            self.act(Act::Back);
        }
    }

    /// El otro botón lateral: vuelve a donde se estaba antes de volver.
    pub fn advance(&mut self) {
        if self.step == 0 && !self.mini && self.finder.is_none() && self.ask.is_none() {
            self.menu = None;
            self.list_menu = None;
            self.shrink();
            self.act(Act::Ahead);
        }
    }

    /// Escape cierra lo que esté más arriba.
    pub fn escape(&mut self) {
        if self.toast.is_some() {
            self.end_toast();
        } else if self.recap.is_some() {
            self.close_recap();
        } else if self.drag.is_some() {
            self.drag = None;
        } else if self.order_menu.is_some() {
            self.order_menu = None;
        } else if self.rail_menu.is_some() {
            self.rail_menu = None;
        } else if self.changes.is_some() {
            self.close_changes();
        } else if self.denied.is_some() {
            self.denied = None;
        } else if self.ask.is_some() {
            self.close_ask();
        } else if self.menu.is_some() || self.list_menu.is_some() {
            self.close_menu();
        } else if self.finder.is_some() {
            self.close_search();
        } else if self.picker.is_some() {
            self.picker = None;
        } else if self.tuner.is_some() {
            self.tuner = None;
        } else if self.big.is_none() && self.looks.is_none() && (self.focus == Some(Field::Filter) || !self.filter().is_empty()) {
            self.act(Act::ClearFilter);
        } else if self.shelf && self.looks.is_none() && self.picks.is_empty() && self.big.is_none() {
            self.shelf = false;
        } else if self.looks.is_some() && self.tongues.is_some() {
            self.tongues = None;
        } else if self.looks.is_some() {
            self.looks = None;
        } else if !self.picks.is_empty() && self.big.is_none() {
            self.picks.clear();
        } else if self.big.is_none() && self.full {
            self.full = false;
        } else {
            self.shrink();
        }
    }

    pub fn input(&mut self) -> Option<&mut Input> {
        self.inputs.get_mut(&self.focus?)
    }

    pub fn enter(&mut self) {
        match self.focus {
            Some(Field::Search) => self.search_enter(),
            Some(Field::ClientId) if !self.logging_in => self.log_in(),
            Some(Field::Key) => self.install(),
            Some(Field::List) if self.ask.is_some() => self.answer(),
            Some(Field::List) => self.enter_list(),
            Some(Field::Filter) => {
                let first = self.sifted().and_then(|all| all.first().copied());
                if let Some(first) = first {
                    self.held = (false, false);
                    self.song(List::View, first, false);
                }
            }
            _ => {}
        }
    }
}

/// Falta el permiso para ver lo que más se escucha.
fn permission() -> String {
    tr("Para mostrar lo que más escuchas, Spotify pide un permiso que Fluify antes no usaba. Toca el botón, acepta en el navegador y vuelve.").to_owned()
}

/// Búsquedas que se recuerdan.
const SEARCHES: usize = 8;
pub const NOTICE: Duration = Duration::from_millis(2800);
/// Lo que tarda en irse una lista borrada.
const LEAVING: Duration = Duration::from_millis(1100);
pub const CLOSING: Duration = Duration::from_millis(560);

/// Que Windows abra, o no, este mismo programa.
fn own_startup(on: bool) -> bool {
    std::env::current_exe().is_ok_and(|program| sys::start_with_windows(&program, on))
}

/// Se puede seguir o guardar.
pub fn keepable(uri: &str) -> bool {
    matches!(api::split(uri), Some(("artist" | "album", _)))
}

pub fn item_of(t: Track) -> player::Item {
    player::Item {
        uri: t.uri,
        name: t.name,
        artists: t.artists,
        album: t.album,
        album_uri: t.album_uri,
        artist: t.artist,
        crew: t.crew,
        cover: t.cover,
        ms: t.ms,
    }
}

/// En cuántos discos se buscan canciones cada vez.
const DIG: usize = 4;
/// Lo que se ve el aviso antes de cerrarse para actualizar.
const UPDATING: Duration = Duration::from_millis(1600);
/// Con cuántos días de anticipación se avisa que vence el reproductor.
const EARLY: i64 = 7;

fn play_on_device(api: &Api, known: Option<String>, what: &Play, from: u64) -> Result<String, api::Error> {
    if let Some(id) = known
        && api.play(&id, what, from).is_ok()
    {
        return Ok(id);
    }
    // Recién activado puede tardar un momento en figurar en la cuenta.
    for wait in [0, 400, 900] {
        std::thread::sleep(Duration::from_millis(wait));
        if let Some(id) = api.device(player::DEVICE)? {
            api.play(&id, what, from)?;
            return Ok(id);
        }
    }
    Err(api::Error::Other(tr("Spotify no ve el reproductor.").into()))
}

/// Los discos de unas canciones, sin repetir.
fn albums_of(tracks: &[Track]) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    for t in tracks {
        if !t.album_uri.is_empty() && out.iter().all(|a| a.uri != t.album_uri) {
            out.push(Tile {
                uri: t.album_uri.clone(),
                name: t.album.clone(),
                note: t.artists.clone(),
                cover: t.cover.clone(),
                ..Tile::default()
            });
        }
    }
    out
}

pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muestra_los_tiempos() {
        assert_eq!(clock(65_000), "1:05");
        assert_eq!(clock(3_725_000), "1:02:05");
    }

    #[test]
    fn se_escribe_en_medio_y_se_reemplaza_todo() {
        let mut i = Input::new("añb");
        i.go(-1, false, false);
        i.insert("ü\n");
        assert_eq!((i.text.as_str(), i.before()), ("añüb", "añü"));
        i.erase(false, false);
        i.erase(true, false);
        assert_eq!(i.text, "añ");
        i.choose_all();
        i.insert("x");
        assert_eq!((i.text.as_str(), i.at), ("x", 1));
        // Por palabras, y con algo elegido.
        let mut i = Input::new("camión azul más");
        i.erase(false, true);
        assert_eq!((i.text.as_str(), i.at), ("camión azul ", 12));
        i.choose_word(8);
        assert_eq!(&i.text[i.chosen().unwrap()], "azul");
        i.go(-1, false, false);
        assert_eq!((i.at, i.chosen()), (7, None));
        i.go(isize::MIN, false, true);
        i.erase(true, false);
        assert_eq!((i.text.as_str(), i.at), ("azul ", 0));
        i.choose_all();
        assert!(i.cut() && i.text.is_empty() && !i.cut());
    }

    #[test]
    fn junta_los_discos_sin_repetir() {
        let t = |a: &str| Track { album_uri: a.into(), ..Track::default() };
        let all = albums_of(&[t("a"), t("b"), t("a"), t("")]);
        assert_eq!(all.len(), 2);
    }
}
