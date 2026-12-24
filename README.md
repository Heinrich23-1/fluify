<p align="center">
  <img src="docs/logo.png" width="112" alt="Logo de Fluify">
</p>

<h1 align="center">Fluify</h1>

<p align="center">Un reproductor liviano para tu cuenta de Spotify Premium, hecho en Rust para Windows.</p>

<p align="center"><a href="#english">English</a></p>

![Fluify con la distribución Riel y el tema negro](docs/capturas/riel.jpg)

> [!IMPORTANT]
> Fluify es un proyecto independiente. No es un producto de Spotify ni está afiliado, patrocinado o aprobado por Spotify. La música, las portadas y los datos de las canciones vienen de Spotify.

Fluify dibuja su propia interfaz con Direct3D 11, sin un navegador adentro, y solo redibuja cuando algo cambia. En una PC con Windows usó 37 MB de memoria, más 34 MB del reproductor de Spotify. En la tuya puede variar.

## Qué tiene

- **En seis idiomas:** español, inglés, portugués, francés, italiano y alemán. Usa el de Windows, y se cambia en Ajustes.
- **Tu música:** agrega archivos MP3, M4A, FLAC, WAV u OGG que tengas en la PC y cámbiales la carátula. Suenan aparte de Spotify, con su propia fila, porque sus reglas no permiten mezclarlos.
- **Crossfade** entre canciones, de 1 a 12 segundos. Lo hace el reproductor de Spotify.
- **Listas a tu manera:** fija arriba las que más usas y arrástralas para cambiarles el lugar. Ese orden queda en tu PC.
- **Buscar en una lista** por canción, artista o álbum, sin importar los acentos.
- **Historial del buscador**, guardado solo en tu PC, que puedes borrar.
- **Animación de inicio** con sonido, que se puede apagar.
- **Tres distribuciones:** Riel, Bloques y Escenario.
- **Cuatro temas:** negro, blanco, vidrio negro y vidrio blanco, con transparencia y tamaño ajustables.
- **Vista grande** con la portada animada.
- **Arrastrar canciones:** para ordenar una lista o soltarlas en otra. También desde la portada de lo que suena y desde el buscador, incluso álbumes y listas enteros. Con `Ctrl` o `Mayús` eliges varias.
- **Fila de reproducción a la vista:** un panel con todo lo que sigue. Se ordena arrastrando, y ahí mismo agregas o quitas canciones.
- **Deshacer:** al quitar canciones, un aviso deja volver atrás durante unos segundos.
- **Sin repetidas:** al agregar una canción, cada lista muestra si ya está.
- **Cambiar de dispositivo:** pasa la música al teléfono, a un parlante o de vuelta a la PC.
- **Novedades** de los artistas que sigues, juntas en una página.
- **Página de cada artista:** sus discos y sencillos, desde cuándo publica, lo último que sacó, sus canciones y su biografía, traída de Wikipedia.
- **Seguir artistas y guardar álbumes** desde su página o con clic derecho.
- **Panel multimedia de Windows:** la canción, su portada y los botones, junto al volumen y en la pantalla de bloqueo.
- **Letras:** en la portada grande, siguen la canción renglón por renglón. Un clic en un renglón te lleva a ese momento. Vienen de [LRCLIB](https://lrclib.net) y se apagan en Sonido.
- **Cómoda de usar:** el nombre de cada artista y álbum lleva a su página, los íconos explican qué hacen, la rueda del mouse apretada desplaza rápido y la barra lateral de Riel queda abierta, angosta o automática.
- **Menú en cada canción:** agregarla a una lista, crear una lista nueva, quitarla, sumarla a la fila, darle Me gusta, ir al artista o al álbum y copiar el enlace.
- **Tus listas:** crear, cambiar el nombre o la imagen y borrar, con el botón "Nueva lista" y clic derecho sobre cada una. Las fotos se recortan y achican solas, con vista previa. Al borrar una lista, tiembla y se esfuma.
- **Tu perfil de Spotify:** nombre, foto, listas, lo que más escuchas y los artistas que sigues. Para editarlo te lleva a Spotify, porque no deja hacerlo desde otras apps.
- **Aleatorio propio**, que no repite artista dos veces seguidas mientras pueda evitarlo.
- **Estadísticas de Spotify:** tus canciones y artistas más escuchados.
- **Modo juego:** una barra chica con atajos de teclado, que aparece sola al abrir un juego.
- **Mini reproductor** siempre a la vista y **modo ambiente** a pantalla completa, con la hora, lo que suena y lo que sigue.
- **Adornos de Navidad y Año Nuevo** en sus fechas, con el cambio de año animado a la medianoche. Se quitan en Apariencia.
- **Inicio con Windows**, opcional, y retomar lo último que sonó.
- **Ondas que siguen la música** en la barra de la canción, en prueba.
- **Se actualiza sola:** al abrir busca una versión nueva y la instala. Se puede apagar en Ajustes. Después te cuenta qué cambió.
- **Aviso** unos días antes de que venza el reproductor de Spotify.

| Bloques, vidrio negro | Escenario, blanco |
| --- | --- |
| ![Distribución Bloques](docs/capturas/bloques.jpg) | ![Distribución Escenario](docs/capturas/escenario.jpg) |

| Vista grande | Menú de una canción |
| --- | --- |
| ![Vista grande](docs/capturas/grande.jpg) | ![Menú de una canción](docs/capturas/menu.jpg) |

La música y las portadas de las capturas son inventadas.

## Qué necesitas

- Windows de 64 bits.
- Una cuenta de **Spotify Premium**.
- Tu propia app en el panel para desarrolladores de Spotify. Es gratis con Premium.
- [Spotify Soloist](https://developer.spotify.com/documentation/soloist), el reproductor oficial sin ventana. **No viene con Fluify**, porque Spotify no permite redistribuirlo: lo descargas de su página.

Cada persona usa su cuenta, su Client ID y su clave de Soloist. No los compartas ni los subas a ningún lado.

## Instalación

![Instalador de Fluify](docs/capturas/instalador.jpg)

1. Descarga el archivo que termina en `-instalador.exe` de la sección [Releases](https://github.com/Heinrich23-1/fluify/releases) y ábrelo.
2. Si quieres, toca **Cambiar** para instalarlo en otra carpeta u otro disco. Después toca **Instalar**. Se instala solo para tu usuario y no pide permisos de administrador.
3. Sigue los tres pasos que muestra la app. Están explicados en la [guía de configuración](docs/configuracion.md).

El programa no está firmado, así que Windows puede avisar que no conoce al autor. Si prefieres no confiar en el `.exe`, puedes compilarlo tú.

Para desinstalarlo, busca Fluify en la lista de aplicaciones de Windows.

Cuando hay una versión nueva, Fluify la baja de Releases, comprueba que el archivo esté completo y la instala al abrirse. Si estás escuchando música, espera a que cierres.

Para mudarlo a otra carpeta, vuelve a abrir el instalador y elígela. Tu sesión y el reproductor de Spotify siguen en `%LOCALAPPDATA%\Fluify`; las portadas y las actualizaciones bajadas van con el programa.

## Atajos de teclado

| Atajo | Qué hace |
| --- | --- |
| `Ctrl` + `K` | Buscar |
| `Ctrl` + `F` | Buscar en la lista abierta |
| `Ctrl` + `J` | Abrir o cerrar la fila de reproducción |
| `Ctrl` + `Z` | Deshacer lo último que quitaste, mientras se ve el aviso |
| `Espacio` | Reproducir o pausar |
| `Ctrl` o `Mayús` + clic | Elegir varias canciones |
| `Ctrl` + `A` | Elegir todas las de la lista |
| `Ctrl` + `→` o `←` | Canción siguiente o anterior |
| `Ctrl` + `M` | Silenciar o devolver el volumen |
| `F11` | Pantalla completa |
| `Alt` + `←` o `→`, o los botones laterales del mouse | Atrás y adelante |
| `Retroceso` | Volver |
| `Esc` | Cerrar lo que esté abierto |

En modo juego funcionan aunque Fluify no esté al frente:

| Atajo | Qué hace |
| --- | --- |
| `Ctrl` + `Alt` + `Espacio` | Reproducir o pausar |
| `Ctrl` + `Alt` + `→` o `←` | Canción siguiente o anterior |
| `Ctrl` + `Alt` + `↑` o `↓` | Volumen |
| `Ctrl` + `Alt` + `F` | Mostrar u ocultar la barra |

## Privacidad

- Tu contraseña se escribe en la página de Spotify. Fluify nunca la ve.
- Los archivos de Tu música no se copian ni salen de tu PC.
- Si Fluify se cierra de golpe, anota el motivo en `%LOCALAPPDATA%\Fluify\cierres.txt`. No se envía a ningún lado.
- El inicio de sesión y la clave de Soloist se guardan cifrados con tu usuario de Windows, en `%LOCALAPPDATA%\Fluify`.
- Fluify no tiene servidor propio ni junta datos de uso. Se conecta con Spotify, con GitHub para buscar versiones nuevas, y con Wikidata y Wikipedia para la biografía al abrir la página de un artista. A esos dos les llega solo el código de ese artista y el nombre de su artículo. Con la letra a la vista, a LRCLIB le llegan el título, el artista, el álbum y la duración de la canción, y nada sobre ti.

## Compilar

Hace falta [Rust](https://rustup.rs), en una versión reciente.

**Desde Linux**, que es como se genera la versión publicada. En Ubuntu o Debian:

```sh
sudo apt install mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

El programa queda en `target/x86_64-pc-windows-gnu/release/fluify.exe`.

**Desde Windows**, con las herramientas de C++ de Visual Studio y el SDK de Windows. Esta forma todavía no se probó:

```sh
cargo build --release
```

El programa queda en `target\release\fluify.exe`. Si vas a compartirlo, ten en cuenta que Rust deja adentro del `.exe` rutas de la PC donde se compiló, y ahí puede aparecer tu nombre de usuario.

Las pruebas se corren con `cargo test`.

**El instalador es el mismo programa.** Si el nombre del archivo contiene `instalador`, se abre como instalador; con cualquier otro nombre, como reproductor.

## Publicar una versión

1. Cambia `version` en `Cargo.toml`, anota los cambios en `CAMBIOS.md` y en `idiomas/cambios-*.md` y compila. Fluify muestra esas notas después de actualizarse.
2. Copia el `.exe` con el nombre `Fluify-X.Y.Z-instalador.exe`.
3. Crea una Release con la etiqueta `vX.Y.Z` y adjunta ese archivo.

Las copias instaladas la encuentran solas. El número de la etiqueta tiene que ser el mismo que el de `Cargo.toml`, y el nombre del archivo tiene que terminar en `-instalador.exe`. Si haces un fork, cambia `REPOSITORY` en `src/actualizar.rs`.

## Cómo está armado

| Carpeta o archivo | Qué contiene |
| --- | --- |
| `src/window.rs`, `src/gpu.rs` | Ventana de Windows y dibujo con Direct3D 11 |
| `src/ui.rs`, `src/text.rs` | Interfaz y texto |
| `src/view.rs`, `src/bloques.rs`, `src/escenario.rs` | Las pantallas y las tres distribuciones |
| `src/api.rs`, `src/login.rs` | Web API de Spotify e inicio de sesión con PKCE |
| `src/player.rs` | Conexión con Soloist |
| `src/musica.rs`, `src/archivos.rs`, `src/tocador.rs`, `src/propias.rs` | Tu música: lista, lectura de archivos y sonido |
| `src/fundido.rs`, `src/inicio.rs` | Transición entre canciones y animación de inicio |
| `src/orden.rs`, `src/busca.rs` | Listas fijadas, su orden, y buscar en una lista |
| `src/idioma.rs`, `idiomas/` | Textos en otros idiomas. Las pruebas avisan si falta traducir alguno |
| `src/reserva.rs` | Lo que Spotify ya contestó de un artista, por un día |
| `src/biografia.rs` | Biografía de los artistas, desde Wikidata y Wikipedia |
| `src/letras.rs` | Letras de las canciones, desde LRCLIB |
| `src/gemelas.rs` | Duración real de lo que suena, y qué copia de la canción se eligió |
| `src/panel.rs` | Panel multimedia de Windows |
| `src/foto.rs` | Recorte de las imágenes para las listas |
| `src/arrastre.rs`, `src/dispositivos.rs`, `src/novedades.rs` | Arrastrar canciones, cambiar de dispositivo y Novedades |
| `src/fila.rs`, `src/repetidas.rs` | Fila de reproducción, deshacer y canciones que ya están en una lista |
| `src/instalador.rs`, `src/actualizar.rs` | Instalador y versiones nuevas |
| `CAMBIOS.md`, `src/cambios.rs` | Notas de cada versión y la ventana que las muestra |
| `src/store.rs` | Lo que se guarda, cifrado |
| `sombras/` | Código de las sombras de la placa de video. Solo hace falta para modificarlas |
| `fuentes/` | Tipografía Sora |

## Licencia

El código usa la [licencia MIT](LICENSE). La tipografía Sora usa la [SIL Open Font License](fuentes/OFL.txt), y las bibliotecas conservan las suyas, reunidas en [LICENCIAS-DE-TERCEROS.txt](LICENCIAS-DE-TERCEROS.txt).

Spotify es una marca de Spotify AB. Al usar Fluify también aceptas las [condiciones para desarrolladores de Spotify](https://developer.spotify.com/terms), que se aplican a tu app y a tu cuenta.

---

## English

**Fluify is a lightweight player for your Spotify Premium account, written in Rust for Windows.** It is available in English, Spanish, Portuguese, French, Italian and German, following your Windows language.

> [!IMPORTANT]
> Fluify is an independent project. It is not a Spotify product and is not affiliated with, sponsored by or endorsed by Spotify. Music, cover art and track data come from Spotify.

Fluify draws its own interface with Direct3D 11, with no browser inside, and only redraws when something changes. On one Windows PC it used 37 MB of memory, plus 34 MB for Spotify's player. Yours may vary.

### Features

- **Your own music:** add MP3, M4A, FLAC, WAV or OGG files from your PC and change their cover. They play apart from Spotify, with their own queue, because its rules do not allow mixing them.
- **Crossfade** between songs, from 1 to 12 seconds, done by Spotify's player.
- **Playlists your way:** pin the ones you use most and drag them to reorder. That order stays on your PC.
- **Search in a playlist** by song, artist or album.
- **Search history**, stored only on your PC, which you can clear.
- **Startup animation** with a chime you can turn off.
- **Three layouts:** Rail, Blocks and Stage.
- **Four themes:** black, white, black glass and white glass, with adjustable transparency and interface size.
- **Full view** with animated cover art.
- **Drag songs** to reorder a playlist or drop them on another one. You can also drag the current cover and search results, including whole albums and playlists. Hold `Ctrl` or `Shift` to select several.
- **Queue panel:** see everything that plays next, drag to reorder it, and add or remove songs.
- **Undo:** after removing songs, a notice lets you bring them back for a few seconds.
- **No duplicates:** when adding a song, each playlist shows whether it is already there.
- **Switch devices:** move the music to your phone, a speaker or back to the PC.
- **New releases** from the artists you follow, on one page.
- **Artist pages:** albums and singles, first release year, latest release, songs and their biography, from Wikipedia.
- **Follow artists and save albums** from their page or with a right click.
- **Windows media panel:** the song, its cover and the buttons, next to the volume and on the lock screen.
- **Lyrics:** in the big cover view, they follow the song line by line. Click a line to jump to it. They come from [LRCLIB](https://lrclib.net) and can be turned off in Sound.
- **Easy to use:** every artist and album name opens its page, icons explain what they do, pressing the mouse wheel scrolls fast, and the Rail sidebar can stay open, narrow or automatic.
- **Song menu:** add to a playlist, create a playlist, remove from a playlist, add to the queue, like, go to the artist or album, and copy the link.
- **Your playlists:** create, rename and delete them or change their image, with the "New playlist" button and by right-clicking each one. Photos are cropped and resized for you, with a preview. A deleted playlist shakes and fades away.
- **Your Spotify profile:** name, photo, playlists, top artists and songs, and the artists you follow. To edit it, Fluify opens Spotify, which does not allow other apps to do it.
- **Its own shuffle**, which avoids playing the same artist twice in a row when it can.
- **Spotify stats:** your top tracks and artists.
- **Game mode:** a small bar with keyboard shortcuts that appears when you open a game.
- **Mini player** that stays on top, and a full-screen **ambient mode** with the time, the current song and the next one.
- **Christmas and New Year decorations** in season, with an animated year change at midnight. Turn them off in Appearance.
- **Optional start with Windows**, and resuming the last thing you played.
- **Waves that follow the music**, experimental.
- **Automatic updates:** it looks for a new version when it opens and installs it. You can turn this off in **Settings**. Afterwards it shows what changed.
- **A reminder** a few days before Spotify's player expires.

### Requirements

- 64-bit Windows.
- A **Spotify Premium** account.
- Your own app in the [Spotify developer dashboard](https://developer.spotify.com/dashboard).
- [Spotify Soloist](https://developer.spotify.com/documentation/soloist), Spotify's official player with no window. **It is not included**, because Spotify does not allow redistributing it.

Everyone uses their own account, Client ID and Soloist key. Do not share or publish them.

### Setup

1. Download the file ending in `-instalador.exe` from [Releases](https://github.com/Heinrich23-1/fluify/releases), open it and choose **Install**. Use **Change** first to pick another folder or drive. It installs only for your user and needs no administrator rights. The program is not signed, so Windows may warn you about an unknown publisher.
2. In the Spotify dashboard, create an app, select **Web API** and add this Redirect URI: `http://127.0.0.1:8989/login`. Paste its **Client ID** into Fluify and choose **Log in**. You do not need the Client Secret.
3. [Download Soloist for Windows](https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates) and leave the `.zip` in your Downloads folder, or use **Choose folder** if it is somewhere else. Create a [Soloist key](https://developer.spotify.com/dashboard/soloist), paste it into Fluify and choose **Continue**.
4. Open Spotify on your phone or PC, on the same network and with the same account. Play a song, open the devices menu and choose **Fluify**. You only do this once.

Each Soloist version expires after 90 days. To update it, download the new one and go to **Appearance > Settings > Player**.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl` + `K` | Search |
| `Ctrl` + `F` | Search in the open playlist |
| `Ctrl` + `J` | Open or close the queue |
| `Ctrl` + `Z` | Undo the last removal, while the notice is showing |
| `Space` | Play or pause |
| `Ctrl` or `Shift` + click | Select several songs |
| `Ctrl` + `A` | Select the whole list |
| `Ctrl` + `→` or `←` | Next or previous song |
| `Ctrl` + `M` | Mute or restore the volume |
| `F11` | Full screen |
| `Alt` + `←` or `→`, or the side buttons of the mouse | Back and forward |
| `Backspace` | Go back |
| `Esc` | Close whatever is open |

In game mode, these work even when Fluify is in the background:

| Shortcut | Action |
| --- | --- |
| `Ctrl` + `Alt` + `Space` | Play or pause |
| `Ctrl` + `Alt` + `→` or `←` | Next or previous song |
| `Ctrl` + `Alt` + `↑` or `↓` | Volume |
| `Ctrl` + `Alt` + `F` | Show or hide the bar |

### Privacy

You type your password on Spotify's page, and Fluify never sees it. Your login and Soloist key are stored encrypted with your Windows user in `%LOCALAPPDATA%\Fluify`. If Fluify closes unexpectedly, it notes the reason in `cierres.txt` in that same folder, and never sends it. Fluify has no server of its own and collects no usage data. Your own music files are never copied or sent anywhere. It connects to Spotify, to GitHub to look for new versions, and to Wikidata and Wikipedia for the biography when you open an artist page. Those two only receive that artist's code and the name of their article. While lyrics are showing, LRCLIB receives the title, artist, album and duration of the song, and nothing about you.

### Building

With a recent version of [Rust](https://rustup.rs), on Ubuntu or Debian:

```sh
sudo apt install mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

On Windows, `cargo build --release` needs the Visual Studio C++ tools and the Windows SDK. This has not been tested yet. If you share a build, note that Rust leaves paths from your PC inside the `.exe`, which may include your username.

The installer is the same program: if the file name contains `instalador`, it opens as the installer. To publish a version, add its notes to `CAMBIOS.md` and to `idiomas/`, name the build `Fluify-X.Y.Z-instalador.exe` and attach it to a Release tagged `vX.Y.Z`, with the same number as in `Cargo.toml`. If you fork the project, change `REPOSITORY` in `src/actualizar.rs`.

### License

The code is under the [MIT License](LICENSE), the Sora font under the [SIL Open Font License](fuentes/OFL.txt), and libraries keep their own licenses, collected in [LICENCIAS-DE-TERCEROS.txt](LICENCIAS-DE-TERCEROS.txt).

Spotify is a trademark of Spotify AB. By using Fluify you also accept the [Spotify developer terms](https://developer.spotify.com/terms), which apply to your app and account.
