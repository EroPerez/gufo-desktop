# gufo-desktop

Aplicación de escritorio para [Gufo](https://github.com/gufo-org/gufo), hecha con
Tauri 2 y Svelte. La interfaz corre en Linux, Windows y macOS; el motor sigue
necesitando una máquina AMD Ryzen AI, que puede ser la misma u otra.

![Chat de gufo-desktop con barra lateral, respuesta con código descargable y selector de modelo](docs/chat.png)

![Vista Modelos: lista del catálogo y detalle del modelo seleccionado](docs/models.png)

<sub>Capturas con datos de ejemplo.</sub>

## Dos motores

**gufo** (directo) y **[strix-serve](https://github.com/EroPerez/strix-serve)**
(el stack en contenedores) se usan a la vez: un selector en Modelos, Extensiones
y Servidor cambia entre ellos, y cada uno tiene su propia tarea en curso, así que
una descarga en uno no bloquea al otro.

Todo corre en este equipo o en el remoto por SSH, según la conexión elegida. El
equipo remoto debe ser Linux. Por URL no se gestiona el motor: hay chat y multimedia.

| Vista | Qué hace |
|---|---|
| Modelos | Lista el catálogo; descarga, verifica, actualiza y borra |
| Extensiones | Instala (registro, carpeta o URL), actualiza y quita |
| Servidor · gufo | Lista lo que está en marcha y lo detiene; arranca los modelos instalados, con sus logs; lo que arranca se detiene al cerrar la app |
| Servidor · strix-serve | Levanta y para el stack, detiene cada servicio en marcha, arranca los modelos instalados, instancias adicionales, componentes, estado, métricas, perfiles y logs; sigue en marcha al cerrar la app |
| Chat | Respuestas en Markdown; las conversaciones se guardan y se exportan a `.md` |
| Ajustes | Ejecutables y carpetas, ficheros de strix-serve, instrucciones de sistema y parámetros del chat, tema, diagnóstico |

- Los ejecutables son `gufo` y `~/.strix-serve/bin/strix-serve`; se cambian en
  Ajustes. Por SSH, si no están en el `PATH` de una sesión no interactiva,
  escribe la ruta completa.
- Una extensión es código nativo que se ejecuta con tus permisos: la app pide
  confirmación antes de instalarla.
- La app no guarda tokens. Para modelos con licencia en Hugging Face, ejecuta
  `hf auth login` en el equipo del motor.
- `strix-serve keys`, `share` y `unshare` no están en la app a propósito:
  imprimen secretos o publican el servidor en Internet.

## Podman, Docker y actualizaciones

En modo local (solo Linux), «Ajustes → gufo → Ejecutar con» elige el `gufo`
instalado o su imagen oficial con **Podman** o **Docker**. Con contenedores, la
app usa tus carpetas de modelos y extensiones, pasa la GPU y la NPU, publica el
servidor solo en `127.0.0.1` y borra el contenedor al pararlo. Las rutas
absolutas que escribas (un `.gguf`, la carpeta de una extensión) se montan en
modo lectura. Con Docker, tu usuario debe estar en el grupo `docker`.

**strix-serve** elige su propio motor (`strix-serve runtime`), que se cambia
desde «Ajustes». Docker requiere una versión de strix-serve que lo admita.

**Actualizar gufo** hace, según el caso:

| Cómo está gufo | Qué se ejecuta |
| --- | --- |
| Contenedor | `pull` de la imagen y `gufo extension update` |
| strix-serve | `strix-serve update` |
| Paquete Debian | `apt-get install --only-upgrade gufo` (pide contraseña) |
| Nix | `nix profile upgrade --all` |
| AUR, archivo o compilado | No se actualiza solo: indica qué hacer |

No actualiza strix-serve ni la propia app.

## Ficheros de strix-serve

«Ajustes → Ficheros de strix-serve» edita, en este equipo o por SSH, la
configuración de cada motor (`engines/gufo/config`, `engines/halogen/config`) y
los perfiles (`state/profiles`), dentro de `~/.strix-serve` o `STRIX_SERVE_HOME` o, si no, `STRIX_SERVE_DIR`.
Se aplican al volver a levantar el stack. Los secretos y ficheros que
strix-serve genera (`state/.env`, `litellm.yaml`) no se tocan.

## Conversaciones

Se guardan solas, una por fichero JSON, en la carpeta de datos de la app (en
Linux, `~/.local/share/io.github.eroperez.gufodesktop/chats`), sin cifrar.
Las últimas aparecen en «Recientes», en la barra lateral, donde se abren, se
borran y se buscan (`Ctrl/Cmd+H`); el botón de descarga del chat exporta la
actual a `.md` en Descargas. Las respuestas se muestran en Markdown: el HTML que traigan
se ve como texto, las imágenes no se cargan y los enlaces se abren en el
navegador.

## Audio, imagen, video y más

Cada modalidad es un `gufo serve <modalidad>` aparte, que carga un modelo. En
**Servidor** se elige la modalidad y se arranca; cada una usa su propio puerto,
así que pueden convivir si la memoria da. La pantalla correspondiente queda
apuntando a ese puerto.

| Vista | Tareas | Modalidad de gufo |
|---|---|---|
| Audio | Transcribir un archivo | `asr` |
| Audio | Transcribir el micrófono mientras hablas | `asr` |
| Audio | Texto a voz, con voces del modelo, descripción de voz o clonación | `tts` |
| Audio | Música y efectos de sonido | `audio-generation` |
| Imagen | Generar y editar (con máscara) | `image` |
| Imagen y Video | Ampliar e interpolar | `frame-postprocess` |
| Video | Generar, con primer y último fotograma | `video` |
| Otras | Embeddings, reranking, decisiones, objetos 3D | `embedding`, `rerank`, `decision`, `object-generation` |

- La modalidad se deduce del modelo (por su extensión en el catálogo o, si es
  una carpeta, por su nombre) al escribirlo en Servidor o al pulsar «Usar» en
  Modelos. Si no se reconoce, se elige a mano.
- Si el servidor lo arrancó otro (por ejemplo una instancia de strix-serve en
  8081), escribe su puerto en la propia pantalla. Vacío usa el de la conexión.
- «Guardar en Descargas» guarda un resultado sin sobrescribir nada; si no lo
  guardas, se pierde al generar otro o cerrar la app.
- `audio-generation`, `frame-postprocess` y `object-generation` son
  experimentales en gufo y sus campos pueden cambiar.
- **En vivo** usa el micrófono predeterminado y `/v1/realtime`; el servidor
  separa las frases en las pausas. El texto aparece mientras hablas con modelos
  que lo admiten y el idioma vacío o `en`; si no, al terminar cada frase.
- **Texto a voz** suena mientras se genera (`/v1/audio/speech/stream`) por la
  salida predeterminada, y al acabar queda el archivo completo. Se desactiva con
  «Escuchar mientras se genera».
- No están las conversaciones de voz a voz ni los adaptadores LoRA por petición.
- En Linux, escuchar y ver resultados necesita GStreamer; el video MP4, además,
  `gstreamer1.0-libav` (lo declara el paquete `.deb`; en `.rpm` instálalo aparte).
  Sin él, el archivo se guarda igual.

## Menús y versión

La barra de menús lleva a cada función (Chat, Multimedia, Modelos, Extensiones,
Servidor, Conexión, Ajustes) y ejecuta las acciones habituales. `Ctrl/Cmd+1…9` cambian de
vista, `Ctrl/Cmd+N` abre un chat y `Ctrl/Cmd+,` los ajustes. La versión aparece
arriba en la barra lateral y en Ayuda → Acerca de.

## Conexión

| Modo | Cuándo | Qué hace |
|---|---|---|
| En este equipo | La app corre en la máquina AMD | Usa `http://127.0.0.1:PUERTO` |
| Remota por SSH | Otra máquina (recomendado) | Abre un túnel con el `ssh` del sistema |
| Remota por URL | VPN o proxy inverso | Usa la URL tal cual |

Gufo no tiene autenticación. Con SSH su puerto sigue cerrado a la red. El modo
URL no envía credenciales, así que úsalo solo dentro de una red privada o VPN.

El túnel no pide contraseñas: necesitas una clave SSH (o un agente) y haber
aceptado la huella del equipo. Comprueba que esto entra sin preguntar nada:

```sh
ssh -o BatchMode=yes usuario@equipo true
```

En Linux, el AppImage crea su lanzador y sus iconos en `~/.local/share` al
abrirse, para verse en el menú de aplicaciones y en la barra de tareas; si el
paquete ya está instalado no lo hace, y al abrirse quita el que hubiera dejado
antes un AppImage, para que no salgan dos. El propio fichero `.AppImage` lo muestra
con icono genérico el gestor de archivos.

La app detecta sola los servidores de `gufo` en marcha (puertos 8080 a 8100 y
los que escribas), los haya arrancado ella, strix-serve o tú: cada uno dice en
`/v1/models` qué sirve, y Audio, Imagen y demás usan el que corresponde. Por
SSH hace falta `curl` en el otro equipo. Con strix-serve, «Servidor → En
marcha» enseña lo que está levantado según `strix-serve status`, con enlaces al
chat, a LiteLLM y a cada API.

«En marcha» también detiene. Un `gufo serve` que la app no arrancó se para tras
confirmarlo: su contenedor con `podman stop` o `docker stop`, o el proceso que
ocupa el puerto (solo en Linux y con `ss`, de `iproute2`). Lo que sirve
strix-serve se para desde su pestaña: cada instancia adicional por separado, los
componentes apagándolos y el modelo principal junto con todo el stack.

## Desarrollo

Requisitos: Node 22, Rust 1.89 o posterior y los
[requisitos de Tauri](https://v2.tauri.app/start/prerequisites/) de tu sistema. En Linux, además, `libasound2-dev` para el audio.

```sh
npm install
npm run tauri dev     # app en modo desarrollo
npm run tauri build   # instaladores del sistema actual
npm run check && npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Publicar una versión

Sube el número en `package.json`, `src-tauri/Cargo.toml` y
`src-tauri/tauri.conf.json` (los tres iguales), actualiza `Cargo.lock` con
`cargo update -p gufo-desktop --manifest-path src-tauri/Cargo.toml`, súbelo todo
y fusiona en `main`. El flujo
`Release` compila los instaladores de Linux, Windows y macOS y publica la
release `vX.Y.Z` con sus sumas SHA-256. Si esa versión ya está publicada no hace
nada. Los instaladores no van firmados con certificado de desarrollador.
