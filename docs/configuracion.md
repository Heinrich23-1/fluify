# Configurar Fluify

Se hace una sola vez. Necesitas tu cuenta de Spotify Premium y el teléfono, o la app de Spotify en la PC.

## 1. Conectar tu cuenta

1. Entra al [panel para desarrolladores de Spotify](https://developer.spotify.com/dashboard) con tu cuenta y crea una app. El nombre puede ser cualquiera.
2. En **Redirect URI** pega esta dirección, tal cual:

   ```
   http://127.0.0.1:8989/login
   ```

3. Marca **Web API** y guarda.
4. Copia el **Client ID** de la app y pégalo en Fluify.
5. Toca **Iniciar sesión** y acepta los permisos en el navegador.

El Client Secret no hace falta: no lo pegues en ningún lado.

Spotify permite [un solo Client ID en modo de desarrollo por persona](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security). Si ya tienes una app creada, usa esa y agrégale la dirección de arriba.

## 2. Sumar el reproductor

Soloist es el reproductor oficial de Spotify, sin ventana. Fluify le dice qué tocar.

1. Descarga Soloist desde la [página de descargas de Spotify](https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates) y déjalo en tu carpeta Descargas. En Windows es un `.zip`, y en Linux, el `.tar.gz` para x86_64. No hace falta descomprimirlo: Fluify lo encuentra y lo instala. Si lo guardaste en otro lado, toca **Elegir carpeta** y marca la que lo contiene.
2. Crea tu [clave de Soloist](https://developer.spotify.com/dashboard/soloist) en el panel de Spotify.
3. Pégala en Fluify y toca **Continuar**.

## 3. Elegir Fluify desde Spotify

1. Abre Spotify en tu teléfono o en la PC, con la misma cuenta y en la misma red que esta PC.
2. Pon una canción, toca el ícono de dispositivos y elige **Fluify**.

Después de esto ya no necesitas tener Spotify abierto.

## Si algo no anda

**Dejó de sonar después de un tiempo.** Cada versión de Soloist vence a los 90 días. Fluify avisa unos días antes: toca **Renovarlo** y sigue los dos pasos. También puedes hacerlo desde Apariencia > Ajustes > **Reproductor**.

**Fluify no aparece entre los dispositivos.** Revisa que las dos partes estén en la misma red y con la misma cuenta. Si Windows pregunta por el firewall, permite el acceso en redes privadas. En Linux, un firewall como `ufw` también puede bloquearlo.

**El navegador muestra un error de "redirect URI".** La dirección del panel tiene que ser igual a la de arriba, con `127.0.0.1` y no `localhost`.

**Pide un permiso al cambiar una playlist, o al ver las estadísticas o tu perfil.** Toca **Dar permiso** y acéptalo en el navegador. Es una sola vez.

**No aparece un parlante o el teléfono.** Abre Spotify en ese dispositivo con tu cuenta y vuelve a tocar el ícono de dispositivos. Spotify no deja manejar algunos equipos desde otras apps.

**No quiero que se actualice sola.** Apaga **Actualizar Fluify** en Apariencia > Ajustes.

**Quiero borrar todo.** En Windows, desinstala Fluify desde la lista de aplicaciones y marca **Borrar también mi cuenta y mis datos**. En Linux, borra el archivo de Fluify y la carpeta `~/.local/share/Fluify`. También puedes quitarle el acceso desde [las apps de tu cuenta de Spotify](https://www.spotify.com/account/apps/).
