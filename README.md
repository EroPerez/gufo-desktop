# gufo-desktop

Aplicación de escritorio para [Gufo](https://github.com/gufo-org/gufo), hecha con
Tauri 2 y Svelte. La interfaz corre en Linux, Windows y macOS; el motor sigue
necesitando una máquina AMD Ryzen AI, que puede ser la misma u otra.

## Servidor

La vista **Servidor** arranca y para `gufo serve` y muestra sus logs, en este
equipo o en el remoto por SSH (según la conexión elegida). El servidor se detiene
al cerrar la app. Para dejarlo como servicio, usa el de gufo y solo conéctate.

- El ejecutable es `gufo`. Por SSH, si no está en el `PATH` de una sesión no
  interactiva, escribe la ruta completa. El equipo remoto debe ser Linux.
- Para usar el contenedor, indica un script que haga `exec podman run --rm -i …
  gufo "$@"` (sin `-t`).
- Si gufo aún no tiene el modelo, lo descarga al arrancar; el progreso sale en
  los logs.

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

## Desarrollo

Requisitos: Node 22, Rust 1.89 o posterior y los
[requisitos de Tauri](https://v2.tauri.app/start/prerequisites/) de tu sistema.

```sh
npm install
npm run tauri dev     # app en modo desarrollo
npm run tauri build   # instaladores del sistema actual
npm run check && npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Pendiente

- Descargar modelos y ejecutar `gufo diagnose`.
- Guardar las conversaciones y mostrar Markdown.
- Voz, imagen y video.
