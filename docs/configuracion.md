# Configurar Fluify

Se hace una sola vez. Vas a necesitar tu cuenta de Spotify Premium y el teléfono, o la app de Spotify en la PC.

## 1. Conectar tu cuenta

1. Entrá al [panel para desarrolladores de Spotify](https://developer.spotify.com/dashboard) con tu cuenta y creá una app. El nombre puede ser cualquiera.
2. En **Redirect URI** pegá esta dirección, tal cual:

   ```
   http://127.0.0.1:8989/login
   ```

3. Marcá **Web API** y guardá.
4. Copiá el **Client ID** de la app y pegalo en Fluify.
5. Tocá **Iniciar sesión** y aceptá los permisos en el navegador.

El Client Secret no hace falta: no lo pegues en ningún lado.

Spotify permite [un solo Client ID en modo de desarrollo por persona](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security). Si ya tenés una app creada, usá esa y agregale la dirección de arriba.

## 2. Sumar el reproductor

Soloist es el reproductor oficial de Spotify, sin ventana. Fluify le dice qué tocar.

1. Bajá Soloist para Windows desde la [página de descargas de Spotify](https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates) y dejá el `.zip` en tu carpeta Descargas. No hace falta descomprimirlo: Fluify lo encuentra y lo instala. Si lo guardaste en otro lado, tocá **Elegir carpeta** y marcá la que lo contiene.
2. Creá tu [clave de Soloist](https://developer.spotify.com/dashboard/soloist) en el panel de Spotify.
3. Pegala en Fluify y tocá **Continuar**.

## 3. Elegir Fluify desde Spotify

1. Abrí Spotify en tu teléfono o en la PC, con la misma cuenta y en la misma red que esta PC.
2. Poné una canción, tocá el ícono de dispositivos y elegí **Fluify**.

Después de esto ya no necesitás tener Spotify abierto.

## Si algo no anda

**Dejó de sonar después de un tiempo.** Cada versión de Soloist vence a los 90 días. Fluify avisa unos días antes: tocá **Renovarlo** y seguí los dos pasos. También podés hacerlo desde Apariencia > Ajustes > **Reproductor**.

**Fluify no aparece entre los dispositivos.** Fijate que las dos partes estén en la misma red y con la misma cuenta. Si Windows pregunta por el firewall, permití el acceso en redes privadas.

**El navegador muestra un error de "redirect URI".** La dirección del panel tiene que ser igual a la de arriba, con `127.0.0.1` y no `localhost`.

**Pide un permiso al cambiar una lista, o al ver las estadísticas o tu perfil.** Tocá **Dar permiso** y aceptalo en el navegador. Es una sola vez.

**No aparece un parlante o el teléfono.** Abrí Spotify en ese dispositivo con tu cuenta y volvé a tocar el ícono de dispositivos. Spotify no deja manejar algunos equipos desde otras apps.

**No quiero que se actualice sola.** Apagá **Actualizar Fluify** en Apariencia > Ajustes.

**Quiero borrar todo.** Desinstalá Fluify desde la lista de aplicaciones de Windows y marcá **Borrar también mi cuenta y mis etiquetas**. También podés quitarle el acceso desde [las apps de tu cuenta de Spotify](https://www.spotify.com/account/apps/).
