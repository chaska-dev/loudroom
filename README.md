<p align="center">
  <img src="branding/logo/icon.svg" width="128" alt="Loudroom logo: a door whose arch is also a sound wave">
</p>

<h1 align="center">Loudroom</h1>

<p align="center">
  <a href="README.md"><img src="docs/buttons/lang-en.svg" height="36" alt="English"></a>
  &nbsp;
  <a href="README.es.md"><img src="docs/buttons/lang-es.svg" height="36" alt="Español"></a>
  &nbsp;
  <a href="README.pt-BR.md"><img src="docs/buttons/lang-pt-br.svg" height="36" alt="Português"></a>
</p>

<p align="center">Your Discord voice channel, alive on your stream.</p>

<p align="center">
  <a href="../../releases"><img src="docs/buttons/releases-en.svg" height="56" alt="Go to Releases"></a>
  &nbsp;
  <a href="https://discord.gg/Vw9HrA229u"><img src="docs/buttons/discord.svg" height="56" alt="Join the Discord"></a>
</p>

Loudroom is a lightweight, native Windows app that shows the people in your Discord voice
channel in OBS. Each one jumps and lights up while they speak and, by default, turns gray
while they are silent. It is written in Rust with a [Slint] interface: no Electron. The preview uses the
WebView2 of Windows and only runs while you look at it.

Loudroom is not affiliated with Discord. The app is in English, Spanish and Portuguese.

[Slint]: https://slint.dev

<p align="center">
  <img src="docs/screenshots/overlay.webp" width="880" alt="The overlay: four blocky 3D characters sit around a campfire and take turns speaking">
</p>

<p align="center">
  <img src="docs/screenshots/house.webp" width="880" alt="The same people in the rooms of a house">
</p>

<p align="center">Animated: 3D characters around the campfire, and the same ones in the house. Any look works in any scene.</p>

<p align="center">
  <img src="docs/screenshots/en/people.webp" width="880" alt="People: pick someone, test their voice, and change their color, hair and accessories">
</p>

<p align="center">People: pick someone, test their voice, and change their color, hair and accessories</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/en/scenes.png" alt="Scenes, the place where people appear"></td>
    <td width="50%"><img src="docs/screenshots/en/looks.png" alt="Looks, the drawing of each person"></td>
  </tr>
  <tr>
    <td align="center">Scenes, the place where people appear</td>
    <td align="center">Looks, the drawing of each person</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/en/row.png" alt="Automatic row, on any side of the screen"></td>
    <td width="50%"><img src="docs/screenshots/en/icons-light.png" alt="Icons for muted and deafened people, light theme"></td>
  </tr>
  <tr>
    <td align="center">Automatic row, on any side of the screen</td>
    <td align="center">Icons for muted and deafened people, light theme</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/en/settings.png" width="50%" alt="Settings: Discord, language, theme, updates and OBS"></td>
  </tr>
  <tr>
    <td colspan="2" align="center">Settings: Discord, language, theme, updates and OBS</td>
  </tr>
</table>

## Install

1. Open [**Releases**](../../releases).
2. Download the `.exe` of the latest version and run it.

**Requirements:** Windows 10 or 11, the Discord desktop app and OBS Studio.

## Set it up

### 1. Create your Discord app

Discord only shares voice activity with apps you authorize, so each person uses their own.
It is free and takes a couple of minutes.

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and press
   **New Application**.
2. In **OAuth2**, add the redirect `http://localhost` and save.
3. Copy the **Client ID** and the **Client Secret**. Never share the secret.

### 2. Connect Loudroom

1. Open Discord, then Loudroom.
2. In **Settings**, paste both values and press **Save and connect**.
3. Accept the permission window that appears in Discord.

Join a voice channel and people show up in **People**. Those who leave stay in **Saved**,
with their color and images, so you can set them up at any time or delete them.

### 3. Add it to OBS

1. In OBS, add a **Browser** source.
2. Paste the address shown in **Settings > OBS**. By default it is
   `http://127.0.0.1:8573/overlay`.
3. Give it the size of your canvas, for example 1920 x 1080. In **Settings**, set the same size.

Keep Loudroom open while you stream. Closing its window leaves it in the tray.
Open Loudroom again to bring it back.

## Features

- **Discord avatars by default**, or your own PNG, GIF or WebP for each person, with
  different images for when they speak, are muted or are deafened.
- **Sets**: a scene and a look in one file, which you create or import. You can still give
  someone a different look.
- **Scenes and looks**: a place for everyone and a drawing for each
  person. Any look works in any scene.
- **3D characters** made with Three.js. Each person has their own skin, hair, clothes and
  accessories, by hand or at random.
- **Your own Blender models**: import a `.glb` for everyone or for a single person, and change
  its colors, parts and animations.
- **An exact color for each person**, with a picker or its hexadecimal code, saved so it is
  always the same.
- **Automatic row**: nine positions, horizontal or vertical, reversed order, spacing and
  margin. Or drag each person wherever you want, also past the edge, to show only their upper body.
- **Icons for muted and deafened people**: the ones included, a symbol or your own image.
- **Delete what you no longer use**: scenes, looks and sets you made or imported have a trash button.
- **Real preview**: what you see in the panel is the overlay itself. Drag people to move or
  resize them. It turns off with one button, and by itself when you minimize the window.
- **Light on your PC**: animations run at 24, 30 or 60 frames per second, as you choose.
- **Three themes**: black, light and reddish.
- **Three languages**: English, Spanish and Portuguese. It starts in the one of Windows, and
  you can change it in **Settings**.
- **Updates from the app**: when there is a new release, an **Update** button appears. It
  replaces the program where it is, without an installer and without leaving old copies.
- **Simulated mode**, to try everything without being in a call.

## Make your own designs

Sets, scenes and looks are HTML files. Press **Create** in any gallery to write one,
or **Import** to bring a file. **Copy guide for AI** copies a guide you can paste
to an AI agent to ask for a design. The same guide is in
[`overlay/designs/AGENTS.md`](overlay/designs/AGENTS.md). It describes every window of the app, the
files each one accepts and their limits, and how to adapt a 3D character you already have.

For a 3D character, press **Create in 3D** in **Looks**, or import a `.glb` model exported from Blender
without compression, of up to 10 MB. The guide explains how to name its parts, colors and
animations so they can be changed in **People**.

To show your designs in the panel, the app takes a picture of them with Edge, Chrome or Brave,
without opening a window. Without any of them, you see an icon instead.

Designs run isolated: they have no access to the internet or to your data.

Made one you like? Share it on [Discord](https://discord.gg/Vw9HrA229u).

## Privacy

- The overlay is only served on your own PC (`127.0.0.1`).
- The client secret and the tokens are kept in Windows Credential Manager, never in a file.
- The app only connects to Discord, to sign in and to download avatars, and to GitHub, to look
  for new versions.

| What | Where |
| --- | --- |
| Settings (`config.json`) | `%APPDATA%\loudroom` |
| Your images | `%APPDATA%\loudroom\images` |
| Downloaded avatars | `%APPDATA%\loudroom\avatars` |
| Your designs | `%APPDATA%\loudroom\masks` |

## Built with

| Technology | What for |
| --- | --- |
| [Rust](https://www.rust-lang.org) | The whole app |
| [Slint] | The panel and the tray icon |
| [Tokio](https://tokio.rs) | Everything that happens at the same time |
| [axum](https://github.com/tokio-rs/axum) | The local server and the live updates of the overlay |
| [wry](https://github.com/tauri-apps/wry) and WebView2 | The preview |
| HTML, CSS, JavaScript | The overlay, without frameworks |
| [keyring](https://crates.io/crates/keyring) | Secrets in Windows Credential Manager |

## Build from source

You need [Rust](https://rustup.rs) 1.96 or newer and the
[C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```powershell
git clone https://github.com/chaska-dev/loudroom.git
```

```powershell
cd loudroom
```

```powershell
cargo run --release
```

To try it with fake people, without Discord:

```powershell
cargo run --release -- --simulate
```

Run the tests with `cargo test`.

### Publish a version

Change `version` in `Cargo.toml`, build once so `Cargo.lock` follows, commit, and push a tag with
the same number. GitHub Actions builds `loudroom.exe` and publishes the release, and the app
offers it as an update.

```powershell
git tag v0.2.0
```

```powershell
git push origin main v0.2.0
```

### Project layout

| Folder | Contents |
| --- | --- |
| `src` | The app: Discord connection, scene, server and settings. |
| `ui` | The panel, in Slint. Colors and sizes are in `ui/theme.slint`, and languages in `ui/translations`. |
| `overlay` | The page OBS loads, its effects and the included designs. |
| `branding` | Logo files and [brand guide](branding/BRAND.md) (in Spanish). |
| `docs` | The pictures in this README. |

Agents that work on the code start at [`AGENTS.md`](AGENTS.md).

## Credits

Made with ❤️ by [chaska](https://github.com/chaska-dev).

The interface is built with [Slint] under its royalty-free license. The headings use
[Bricolage Grotesque](https://github.com/ateliertriay/bricolage), under the
[SIL Open Font License](ui/fonts/OFL.txt). The 3D characters use [Three.js](https://threejs.org), under
the MIT license.

## License

[MIT](LICENSE): you may use, copy, modify and distribute the code freely, as long as the
copyright notice is kept.
