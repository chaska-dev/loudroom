# Loudroom, for agents

Loudroom is a Windows app, in Rust and [Slint](https://slint.dev), that shows the people of a Discord
voice channel in OBS through a local web page.

**To make a scene, a look, a 3D character or a set, do not change the app.** Follow
[`overlay/designs/AGENTS.md`](overlay/designs/AGENTS.md). It also describes every window and the files
each one accepts. The rest of this page is for changing the code.

## Where things are

| Path | Contents |
| --- | --- |
| `src/app.rs`, `src/scene.rs`, `src/config.rs` | State, what is drawn, and what is saved |
| `src/voice` | Discord, and the simulated source used for tests |
| `src/server.rs` | Local server: overlay, scenes, looks, images and WebSocket |
| `src/designs.rs`, `src/models.rs`, `src/options.rs` | Saved designs, `.glb` files and options of each person |
| `src/capture.rs` | Pictures of the designs, taken with a hidden browser |
| `src/panel` | Connects the panel, the preview and the thumbnails |
| `ui/*.slint` | The panel. Each window has its file: `people`, `placement`, `designs` (scenes, looks and sets), `badges` (icons) and `settings` |
| `ui/translations` | English and Portuguese. Spanish is the text in the code |
| `overlay` | The page OBS loads. `three/characters.js` draws all the 3D people with one engine |
| `overlay/designs` | Included designs, and the guide that **Copy guide for AI** copies |

## Commands

```powershell
cargo run --release -- --simulate
```

This opens the app with fake people, without Discord. Set `LOUDROOM_DATA_DIR` to a temporary folder to
keep the user's own settings apart.

Before finishing, run `cargo fmt`, `cargo clippy --all-targets` and `cargo test`.

## Rules

- Every text of the panel goes in the three languages: `@tr(...)` in Slint with both `.po` files, and
  `tr!(spanish, english, portuguese)` in Rust.
- Designs come from strangers. Keep them in the sandbox, without network.
- One WebGL engine for everyone. Browsers drop the oldest ones after 16.
- The three READMEs say the same. Change them together.
- If a window, a limit or a format changes, update `overlay/designs/AGENTS.md` too: the app copies it
  to the user's AI.
