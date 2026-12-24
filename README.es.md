<p align="center">
  <img src="branding/logo/icon.svg" width="128" alt="Logo de Loudroom: una puerta cuyo arco también es una onda de sonido">
</p>

<h1 align="center">Loudroom</h1>

<p align="center">
  <a href="README.md"><img src="docs/buttons/lang-en.svg" height="36" alt="English"></a>
  &nbsp;
  <a href="README.es.md"><img src="docs/buttons/lang-es.svg" height="36" alt="Español"></a>
  &nbsp;
  <a href="README.pt-BR.md"><img src="docs/buttons/lang-pt-br.svg" height="36" alt="Português"></a>
</p>

<p align="center">Tu canal de voz de Discord, vivo en tu stream.</p>

<p align="center">
  <a href="../../releases"><img src="docs/buttons/releases-es.svg" height="56" alt="Ir a Releases"></a>
  &nbsp;
  <a href="https://discord.gg/Vw9HrA229u"><img src="docs/buttons/discord.svg" height="56" alt="Únete al Discord"></a>
</p>

Loudroom es una app ligera y nativa para Windows que muestra en OBS a las personas de tu canal
de voz de Discord. Cada una salta y se ilumina al hablar, y por defecto queda gris cuando está
callada. Está escrita en Rust con una interfaz en [Slint]: sin Electron. La vista
previa usa el WebView2 de Windows y solo funciona mientras la miras.

Loudroom no está afiliada a Discord.

[Slint]: https://slint.dev

<p align="center">
  <img src="docs/screenshots/overlay.webp" width="880" alt="El overlay: cuatro personajes 3D de bloques alrededor de una fogata hablan por turnos">
</p>

<p align="center">
  <img src="docs/screenshots/house.webp" width="880" alt="Las mismas personas en las piezas de una casa">
</p>

<p align="center">Animado: personajes 3D en la fogata, y los mismos en la casa. Cualquier aspecto sirve en cualquier escena.</p>

<p align="center">
  <img src="docs/screenshots/es/people.webp" width="880" alt="Personas: eliges a alguien, pruebas su voz y cambias su color, peinado y accesorios">
</p>

<p align="center">Personas: eliges a alguien, pruebas su voz y cambias su color, peinado y accesorios</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/es/scenes.png" alt="Escenas, el lugar donde aparece la gente"></td>
    <td width="50%"><img src="docs/screenshots/es/looks.png" alt="Aspectos, el dibujo de cada persona"></td>
  </tr>
  <tr>
    <td align="center">Escenas, el lugar donde aparece la gente</td>
    <td align="center">Aspectos, el dibujo de cada persona</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/es/row.png" alt="Fila automática, en cualquier lado de la pantalla"></td>
    <td width="50%"><img src="docs/screenshots/es/icons-light.png" alt="Iconos para silenciados y ensordecidos, tema claro"></td>
  </tr>
  <tr>
    <td align="center">Fila automática, en cualquier lado de la pantalla</td>
    <td align="center">Iconos para silenciados y ensordecidos, tema claro</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/es/settings.png" width="50%" alt="Ajustes: Discord, idioma, tema, actualizaciones y OBS"></td>
  </tr>
  <tr>
    <td colspan="2" align="center">Ajustes: Discord, idioma, tema, actualizaciones y OBS</td>
  </tr>
</table>

## Instalación

1. Abre [**Releases**](../../releases).
2. Descarga el `.exe` de la última versión y ejecútalo.

**Requisitos:** Windows 10 u 11, la app de escritorio de Discord y OBS Studio.

## Configuración

### 1. Crea tu app de Discord

Discord solo comparte la actividad de voz con apps que tú autorizas, así que cada persona usa
la suya. Es gratis y toma un par de minutos.

1. Abre el [portal de desarrolladores de Discord](https://discord.com/developers/applications)
   y pulsa **New Application**.
2. En **OAuth2**, agrega la redirección `http://localhost` y guarda.
3. Copia el **Client ID** y el **Client Secret**. Nunca compartas el secret.

### 2. Conecta Loudroom

1. Abre Discord y luego Loudroom.
2. En **Ajustes**, pega los dos datos y pulsa **Guardar y conectar**.
3. Acepta la ventana de permiso que aparece en Discord.

Entra a un canal de voz y las personas aparecerán en **Personas**. Quienes salen quedan en
**Guardados**, con su color y sus imágenes, para configurarlos cuando quieras o eliminarlos.

### 3. Agrégalo a OBS

1. En OBS, agrega una fuente **Navegador**.
2. Pega la dirección que aparece en **Ajustes > OBS**. Por defecto es
   `http://127.0.0.1:8573/overlay`.
3. Ponle el tamaño de tu lienzo, por ejemplo 1920 x 1080. En **Ajustes**, usa el mismo.

Deja Loudroom abierta mientras transmites. Si cierras su ventana, sigue en la bandeja.
Para recuperarla, abre Loudroom otra vez.

## Características

- **Foto de Discord por defecto**, o tu propio PNG, GIF o WebP para cada persona, con otras
  imágenes para cuando habla, está en silencio o ensordecida.
- **Conjuntos:** una escena y un aspecto en un solo archivo, que creas o importas. Igual puedes
  darle otro aspecto a alguien.
- **Escenas y aspectos:** un lugar para todos y un dibujo para cada persona. Cualquier aspecto
  sirve en cualquier escena.
- **Personajes 3D** hechos con Three.js. Cada persona tiene los suyos: piel, pelo, ropa y
  accesorios, a mano o al azar.
- **Tus propios modelos de Blender:** importa un `.glb` para todos o para una sola persona, y
  cambia sus colores, piezas y animaciones.
- **Un color exacto para cada persona**, con un selector o su código hexadecimal, guardado para
  que siempre sea el mismo.
- **Fila automática:** nueve posiciones, horizontal o vertical, orden invertido, separación y
  margen. O arrastra a cada persona adonde quieras, también más allá del borde, para mostrar solo
  medio cuerpo.
- **Iconos para silenciados y ensordecidos:** los incluidos, un símbolo o tu propia imagen.
- **Borra lo que ya no uses:** las escenas, los aspectos y los conjuntos que creaste o importaste
  tienen un botón de papelera.
- **Vista previa real:** lo que ves en el panel es el mismo overlay. Arrastra a las personas para
  moverlas o cambiar su tamaño. Se apaga con un botón, y sola cuando minimizas la ventana.
- **Liviana para tu PC:** las animaciones van a 24, 30 o 60 cuadros por segundo, a tu elección.
- **Tres temas:** negro, claro y rojizo.
- **Tres idiomas:** español, inglés y portugués. Empieza en el de Windows y se cambia en
  **Ajustes**.
- **Se actualiza desde la app:** cuando hay una versión nueva aparece el botón **Actualizar**.
  Reemplaza el programa donde está, sin instalador y sin dejar copias viejas.
- **Modo simulado**, para probar todo sin estar en una llamada.

## Crea tus propios diseños

Los conjuntos, las escenas y los aspectos son archivos HTML. Pulsa **Crear** en cualquier
galería para escribir uno, o **Importar** para traer un archivo. **Copiar guía para IA** copia
una guía que puedes pegarle a un agente de IA para pedirle un diseño. La misma guía está en
[`overlay/designs/AGENTS.md`](overlay/designs/AGENTS.md) (en inglés). Describe cada ventana de la app,
qué archivos acepta cada una y sus límites, y cómo adaptar un personaje 3D que ya tengas.

Para un personaje 3D, pulsa **Crear en 3D** en **Aspectos**, o importa un modelo `.glb` exportado de
Blender sin compresión, de hasta 10 MB. La guía explica cómo nombrar sus piezas, colores y
animaciones para que se puedan cambiar en **Personas**.

Para mostrar tus diseños en el panel, la app les saca una captura con Edge, Chrome o Brave, sin
abrir una ventana. Si no tienes ninguno, verás un icono.

Los diseños corren aislados: no tienen acceso a internet ni a tus datos.

¿Hiciste uno que te gusta? Compártelo en [Discord](https://discord.gg/Vw9HrA229u).

## Privacidad

- El overlay solo se sirve en tu propio PC (`127.0.0.1`).
- El client secret y los tokens se guardan en el Administrador de credenciales de Windows,
  nunca en un archivo.
- La app solo se conecta a Discord, para iniciar sesión y descargar las fotos, y a GitHub, para
  buscar versiones nuevas.

| Qué | Dónde |
| --- | --- |
| Ajustes (`config.json`) | `%APPDATA%\loudroom` |
| Tus imágenes | `%APPDATA%\loudroom\images` |
| Fotos descargadas | `%APPDATA%\loudroom\avatars` |
| Tus diseños | `%APPDATA%\loudroom\masks` |

## Construido con

| Tecnología | Para qué |
| --- | --- |
| [Rust](https://www.rust-lang.org) | Toda la app |
| [Slint] | El panel y el icono de la bandeja |
| [Tokio](https://tokio.rs) | Todo lo que pasa al mismo tiempo |
| [axum](https://github.com/tokio-rs/axum) | El servidor local y los cambios en vivo del overlay |
| [wry](https://github.com/tauri-apps/wry) y WebView2 | La vista previa |
| HTML, CSS, JavaScript | El overlay, sin frameworks |
| [keyring](https://crates.io/crates/keyring) | Los secretos en el Administrador de credenciales de Windows |

## Compilar desde el código fuente

Necesitas [Rust](https://rustup.rs) 1.96 o posterior y las
[Build Tools de C++](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```powershell
git clone https://github.com/chaska-dev/loudroom.git
```

```powershell
cd loudroom
```

```powershell
cargo run --release
```

Para probarla con personas simuladas, sin Discord:

```powershell
cargo run --release -- --simulate
```

Ejecuta las pruebas con `cargo test`.

### Publicar una versión

Cambia `version` en `Cargo.toml`, compila una vez para que `Cargo.lock` la siga, haz commit y sube
una etiqueta con el mismo número. GitHub Actions compila `loudroom.exe` y publica la versión, y la
app la ofrece como actualización.

```powershell
git tag v0.2.0
```

```powershell
git push origin main v0.2.0
```

### Estructura del proyecto

| Carpeta | Contenido |
| --- | --- |
| `src` | La app: conexión con Discord, escena, servidor y ajustes. |
| `ui` | El panel, en Slint. Los colores y tamaños están en `ui/theme.slint`, y los idiomas en `ui/translations`. |
| `overlay` | La página que carga OBS, sus efectos y los diseños incluidos. |
| `branding` | Archivos del logo y [guía de marca](branding/BRAND.md). |
| `docs` | Las imágenes de este README. |

Los agentes que trabajan en el código empiezan por [`AGENTS.md`](AGENTS.md) (en inglés).

## Créditos

Hecho con ❤️ por [chaska](https://github.com/chaska-dev).

La interfaz está hecha con [Slint] bajo su licencia libre de regalías. Los títulos usan
[Bricolage Grotesque](https://github.com/ateliertriay/bricolage), con licencia
[SIL Open Font License](ui/fonts/OFL.txt). Los personajes 3D usan [Three.js](https://threejs.org), con
licencia MIT.

## Licencia

[MIT](LICENSE): puedes usar, copiar, modificar y distribuir el código libremente, siempre que
se conserve el aviso de copyright.
