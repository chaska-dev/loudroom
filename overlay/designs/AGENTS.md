# Making designs for Loudroom

**Loudroom** is a Windows app that shows the people of a Discord voice channel in OBS. Its
overlay is a transparent web page. This guide explains how to write designs for it, whether
you are a person or an AI agent asked to "make the overlay look like X".

There are three kinds of design. Scenes and looks are separate, and any look works inside any
scene. A set is both in one file.

| Kind | What it is | Examples |
| --- | --- | --- |
| **Scene** | The place. One per overlay. People are put inside automatically. | A house, a campfire, a spaceship |
| **Look** | How one person is drawn, in 2D or in 3D. The app repeats it for each person. | A star, a ghost, a round photo, a blocky 3D character |
| **Set** | Everything in one file: how people are drawn and, optionally, a place. | A star of a different color for each person |

Choose the kind like this:

1. The character has its own way to **enter, leave or throw particles**, or the user wants
   one thing ready to use: write a **set**. Never split it into a scene and a look.
2. Only the drawing of a person changes: write a **look**. For a 3D character, or one that each
   person customizes, write a **3D look**.
3. Only the place changes: write a **scene**.

## What the app already does

Do not program any of this, and do not ask the user to edit the HTML for it:

- It gives each person a color the first time they appear, and **saves it forever**. The user
  changes it in **People**, to any exact color. The design only has to use `var(--color)`.
- In **People**, the user gives anyone another look or their own image, hides them, and changes
  their size and order. With a set too: whoever has a look of their own is not drawn by the set.
- In **Placement**, the user chooses the side of the screen, the direction and the spacing.
- It adds and removes people when they join and leave the channel, and knows who is speaking,
  muted or deafened.

Designs have **no storage**. Do not use `localStorage`, lists of names or settings pages.

## The app, window by window

Use this to decide where each thing goes, and to tell the user which button to press. Names are in
English, with the ones of the app in Spanish and Portuguese.

| Window | What it is for | What is loaded there |
| --- | --- | --- |
| **People** (Personas, Pessoas) | One person at a time: look, color, options, images, size and order | Look `.html` or model `.glb` for that person only. Pictures |
| **Placement** (Colocación, Posição) | Where the row goes, or each person by hand | Nothing |
| **Scenes** (Escenas, Cenas) | The place, one for everyone | Scene `.html` |
| **Looks** (Aspectos, Visuais) | The drawing of everyone who has no look of their own | Look `.html` or model `.glb` |
| **Sets** (Conjuntos, Conjuntos) | A place and a drawing together | Set `.html` |
| **Icons** (Iconos, Ícones) | The mark over muted and deafened people | One picture for each |
| **Settings** (Ajustes, Ajustes) | Discord, language, theme, OBS and updates | Nothing |

| File | Limits | It goes in |
| --- | --- | --- |
| `.html` | UTF-8, 15 MB, everything inside the file | **Import** in **Scenes**, **Looks**, **Sets** or **People** |
| `.glb` | 10 MB, without Draco, Meshopt or KTX2 | **Import** in **Looks** or **People** |
| PNG, GIF, WebP | 10 MB, 4096 px on each side | Images in **People** and **Icons** |

Nothing else can be loaded: no `.gltf`, `.fbx`, `.vrm`, `.blend`, `.zip`, SVG, JPG or video files.
Convert them first. A folder with several files must become a single one.

### People

- **In call** lists who is in the channel, and **Saved** who was there before. Everything about a
  person is remembered.
- Their look: **Shared** follows the one in **Looks**, **Their image** uses pictures, and the rest
  are the saved looks. **Import** adds one just for this person.
- **Their color**, exact, with a picker or a code such as `#e8503a`. It is `var(--color)` in 2D and
  `color` in 3D. The other circles are the color options of a 3D look.
- **Customize** shows the options of a 3D look, with a button for random values and another to
  go back.
- **Their images** appears instead, with **Their image**: one for silent, speaking, muted and
  deafened. Only the first is needed.
- **On screen**: order, size, jump while speaking, gray until they speak, face the other way, and
  hide from the overlay.

### Placement

**In a row** has nine positions, the order of the people in the channel, horizontal or vertical,
reversed order, spacing and distance to the edge. People are put in order by dragging them, in the list or in the preview. A negative distance cuts everyone with the edge. **Free** lets the user drag and resize each
person in the preview, also past the edge, for example to show a 3D character from the waist up. It is off while the scene has
`data-people`, because then the scene places them.

### Scenes, Looks and Sets

These three are galleries. Pressing a card uses it. They share these buttons:

- **Create** opens an example in the code editor. Paste the file there and press **Save and use**.
  **Create in 3D**, only in **Looks**, opens a character made with Three.js.
- **Import** opens a file. The kind of design is that of the window where it is imported, so a scene
  imported in **Looks** does not work.
- `</>` opens the code of a design, up to 200 KB. The included ones are saved as a copy.
- The trash button deletes a design made or imported by the user. It asks first, and cannot be undone.
- **Copy guide for AI** copies this guide.

A set replaces the scene and the look for everyone. While one is in use, **Scenes** and **Looks** are
locked. A person can still have their own look.

### Icons

For muted and for deafened: nothing, the included icon, a symbol (an emoji or a short text) or a
picture. The corner and the size are shared by both.

### Settings

Client ID and secret of Discord, language, theme, starting with Windows, updates, and what OBS needs:
the address of the overlay, the size of the scene and the frames per second. If a scene looks cut or
small, check that this size and the one of the Browser source are the same.

## What to deliver

- One self-contained HTML file per design, in UTF-8, of 15 MB at most. Under 200 KB it can
  also be edited inside the app.
- If you can only answer in a chat, reply with the whole file in one code block. The user
  pastes it in **Sets**, **Scenes** or **Looks** > **Create** and presses **Save and use**. With a
  file, they use **Import**. The app may show these names in Spanish (**Conjuntos**,
  **Escenas**, **Aspectos**, **Crear**, **Guardar y usar**, **Importar**) or Portuguese.
- `<html>`, `<head>` and `<body>` tags are not needed.

## Rules for all

- **No network.** Requests, web fonts, CDNs, external images and links are blocked. Draw with
  HTML, CSS and inline SVG, or embed files as `data:` URLs. System fonts work.
- **Keep the background transparent** wherever the game or camera must be visible. Do not
  paint the whole page unless the user asks for a full background.
- It runs in the browser of OBS (Chromium 127 in OBS 31). Do not rely on newer features.
- It is video, not a web page: nobody clicks, scrolls or hovers.
- It runs for hours next to a game, so it must be light. See **Frame rate and weight**.
- Do not invent people, names or voice activity. The app provides them.

## Frame rate and weight

The app draws every design at **30 frames per second**, or at 24 or 60 if the user chooses so in
the settings. It holds and moves these by itself, so write them as usual:

- CSS animations and transitions, and `element.animate(...)`.
- `requestAnimationFrame`. Use its time, or `performance.now()`, to know how far to move. Never
  move a fixed distance per call, or the speed changes with the frame rate.

It cannot slow down these, so follow the limit in the file:

- `setInterval` and `setTimeout` loops: 33 ms or more between two changes of the page.
- SVG `<animate>` elements, videos and animated images: do not use them for movement that never
  stops. Use CSS.

The cost grows with the number of people, the size of what changes and the frame rate. For 20
people at once:

- Animate only `transform` and `opacity`. Do not animate `filter`, `box-shadow`, `width`, `top`
  or gradients.
- For a glow, use a still `radial-gradient` and animate its `opacity`, instead of `blur()` or
  `drop-shadow()`.
- `mask`, `mix-blend-mode` and `backdrop-filter` are expensive on something that moves. Use at
  most one per person.
- Keep people who are silent still, or almost. Save the movement for whoever speaks.
- Embedded pictures: 512 px on the longest side for a person, and the size of the scene, 1920 x
  1080 at most, for a background. Use WebP.
- One `<canvas>` at most, never larger than the scene. Do not multiply it by `devicePixelRatio`.
- Stop timers and loops while there is nothing to draw.

## Scenes

The page has the size of the OBS scene, usually 1920 x 1080. Use `vw`, `vh` and percentages,
so it works with any size.

Mark where people go with `data-people`:

```html
<style>
  .room {
    position: absolute;
    left: 10vw;
    bottom: 0;
    width: 40vw;
    height: 35vh;
    background: #6f7fc4;
  }
</style>
<div class="room" data-people></div>
```

- With **several** `data-people` elements, people are shared out evenly. Each person stays in
  the same one until they leave.
- With **none**, people appear on top of the scene, where the user placed them in the app.
- People shrink to fit, so give each container a definite width and height. Leave the
  container empty: the app adds and removes its children.
- The default is a centered flex row that stands on the bottom edge. Change it with normal CSS
  on the container (`gap`, `padding`, `align-content`, `justify-content`, `display: grid`...).
- For a fixed size, set `--person-size: 180px` on the container.
- The app animates the `transform` and `width` of each person. To move people, animate the
  container, or use the separate `translate` and `rotate` properties on
  `.person > .motion`.
- People are flat pictures, also the 3D ones, so `rotateY()` turns them like a card. To see the
  back of a 3D person, animate `--turn` on `.person`, an angle such as `360deg`. In 2D it does
  nothing.

React to people with CSS. Each one is a `.person`, with the classes `.speaking`, `.muted`
and `.deafened` while that is true (deafened people are usually muted too):

```css
.room:has(.speaking) { filter: brightness(1.2); }  /* someone here is speaking */
.room:not(:has(.person)) { filter: brightness(0.4); }  /* nobody here */
```

### JavaScript in scenes

Inline scripts work. The `people` event fires on every change, with the full list:

```html
<script>
  addEventListener('people', ({ detail }) => {
    // [{ id, name, speaking, muted, deafened, color, image }]
    document.querySelector('#count').textContent = detail.length;
  });
</script>
```

`image` is a URL for an `<img>`, `color` is a CSS color. There is no storage and no access to
the app. Always show names with `textContent`, never with `innerHTML`.

## Looks

A look draws **one** person inside a square box. Fill it with `height: 100%`. The size is
chosen by the user, from 40 to 2000 px, so use percentages or an SVG with a `viewBox`.

```html
<style>
  .robot { height: 100%; }
  .robot svg { width: 100%; height: 100%; overflow: visible; }
  .mouth { transform-origin: 50px 70px; transform: scaleY(0.2); }
  .speaking .mouth { animation: talk 250ms infinite alternate; }
  @keyframes talk { to { transform: scaleY(1); } }
</style>
<div class="robot" data-own-effects>
  <svg viewBox="0 0 100 100">
    <rect x="15" y="20" width="70" height="65" rx="12" fill="var(--color)" />
    <circle cx="36" cy="45" r="7" /><circle cx="64" cy="45" r="7" />
    <rect class="mouth" x="35" y="62" width="30" height="14" rx="4" />
  </svg>
</div>
```

| You can use | What it does |
| --- | --- |
| `var(--color)` | Color of this person. The user can change it. |
| `var(--random)` | Number from 0 to 1, always the same for the same person. |
| `.speaking` | Class on an ancestor while they talk. Write `.speaking .mouth { ... }`. |
| `.muted`, `.deafened` | Same, while their microphone or their audio is off. |
| `data-name` | Attribute: the element shows the person's name. |
| `<img data-image>` | Shows their image (their Discord avatar or one chosen by the user), also the one for speaking. |
| `data-own-effects` | Attribute on any element: turns off the jump and the gray of the app. |

- **Without `data-own-effects`**, the app makes the person gray while silent and makes them
  jump while speaking. Add it when the look has its own reaction.
- Make silence and speech clearly different. It is the point of the overlay.
- Use `var(--color)` for the main color, so people are easy to tell apart. For lighter tones:
  `color-mix(in srgb, var(--color) 50%, white)`.
- So people do not move in sync, start animations at different times:
  `animation-delay: calc(var(--random) * -4s)`.
- Styles are private: they do not affect the scene or other looks, and class names never
  clash. `@font-face` does not work here.
- Scripts are removed. Use CSS animations, or write a 3D look.
- The app also animates people when they enter and leave.
- The app draws its own icon in a corner over muted and deafened people. The user chooses it
  in **Icons**, so do not draw another one. Closing the eyes or lowering the head is fine.

## 3D looks

The app includes [Three.js](https://threejs.org) (r188). A 3D look has a script marked with
`data-character` that builds **one** person. The app creates the camera, the lights and the
canvas, and draws everyone at once, so do not create a renderer, a scene or a loop.

```html
<script type="application/json" data-options>
[
  { "id": "skin", "name": "Skin", "type": "color", "colors": ["#f2c9a1", "#7a4a2f"] },
  { "id": "hat", "name": "Hat", "type": "choice", "choices": [
    { "id": "none", "name": "None" }, { "id": "top", "name": "Top hat" }
  ] }
]
</script>
<script data-character>
  loudroom.character(({ THREE, root, color, options, random, name }) => {
    const body = new THREE.Mesh(
      new THREE.CapsuleGeometry(0.25, 0.4),
      new THREE.MeshStandardMaterial(),
    );
    body.material.color = color; // Assign it. Do not copy it.
    body.position.y = 0.45;
    root.add(body);
    return {
      update({ time, delta, voice, speaking, muted, deafened }) {
        body.scale.y = 1 + Math.sin(time * 14 + random * 6) * 0.1 * voice;
      },
    };
  });
</script>
```

- **Space:** the box of the person is 1 x 1. Feet at `y = 0`, head below `y = 1`, centered on
  `x = 0` and `z = 0`, looking toward `+Z`. There is a margin of a quarter on each side for arms
  and jumps. Anything beyond it is cut.
- `root` is a `THREE.Group`. Add everything there.
- `color` is the color of the person, and color options are also `THREE.Color` objects. **Use the
  same object** in the materials, `material.color = color`, and they change by themselves when
  the user picks another one. When any other option changes, the function runs again.
- `random` goes from 0 to 1 and is always the same for the same person. Use it so people do not
  move in sync.
- `update` runs in every frame. `time` and `delta` are seconds. `voice` goes smoothly from 0,
  silent, to 1, speaking: multiply movement by it.
- `dispose()`, also returned, is optional. Geometries and materials are freed by the app.
- 3D looks react to the voice by themselves. To use the jump and the gray of the app instead, add
  `<meta data-app-effects>` to the file.
- `MeshStandardMaterial` and `MeshLambertMaterial` get the lights of the app. The front of a
  character then has about the exact color chosen.
- There is no network: make textures with `THREE.DataTexture`, `THREE.CanvasTexture`, or
  `THREE.TextureLoader` with a `data:` URL.
- Keep it light: under 100 meshes and 20 000 triangles per person, without shadows. Share
  geometries and textures by creating them once, outside `loudroom.character`. `THREE` is also a
  global there.

### Options for each person

`data-options` holds a JSON list, of 40 at most. The app shows a control for each one in
**People**, saves what each person has, and passes the values in `options`. They also work in the
models described below, but not in 2D looks or sets.

| `type` | Fields | Value |
| --- | --- | --- |
| `color` | `colors`: each person gets one of them. Or `default`. | `THREE.Color` |
| `choice` | `choices`: list of `{ "id", "name" }`. Without `default`, each person gets one. | The `id` |
| `range` | `min`, `max`, `step` and `default`, whole numbers | Number |
| `toggle` | `default` | `true` or `false` |

`name` is a text, or a list with the text in Spanish, English and Portuguese. Offer what tells
people apart, such as skin, hair, clothes and accessories, and leave out `default` there, so
everyone starts different.

### Models from Blender and other programs

A `.glb` file needs no code. The user imports it in **Looks**, for everyone, or in **People**, for
one person. The app finds what it can change. To prepare the model:

- Export as **glTF Binary (.glb)**, 10 MB at most, with compression (Draco, Meshopt, KTX2) off.
  Textures inside, of 1024 px at most.
- It looks toward `-Y` in Blender, which is `+Z` in the file. The app scales it to fit and stands
  it on the floor. If it looks elsewhere, the user turns it in **People**.
- **Color:** the material with `color`, `shirt` or `main` in its name takes the color of the
  person. Materials without a texture can be changed one by one.
- **Parts:** objects called `group:choice`, such as `hat:cap` and `hat:crown`, become a choice
  where only one is seen. Repeated names with `.001` belong to the same choice.
- **Animations:** `idle`, `talk` and `muted` play in each state. The user can choose others.
  Without `talk`, the whole model bounces while speaking.

### Adapting a character that already exists

The user may bring a web page that shows a model, with its own renderer, camera, lights and mouse
controls. It cannot be imported as a look. Do one of these:

1. If there is a `.glb`, use it as it is. This is enough when it only needs colors, parts and
   animations.
2. If the page has behavior worth keeping, such as faces, blinking or movement by code, write a 3D
   look. Keep only the code that builds and moves the character, put its meshes in `root`, and move
   the loop to `update`. Remove the renderer, scene, camera, lights, controls, buttons and any loader
   from a CDN. Turn its buttons into `data-options`.

A model over 10 MB is nearly always heavy because of its textures. Reduce them to 1024 px in WebP or
JPEG, remove the meshes and animations that are not used, and export again without compression. If
only the upper body will be seen, delete the legs: what is out of the frame still costs.

Ask whether the user has the right to use the model before helping to share it.

### Three.js in scenes and sets

Scenes and sets can use it too, with `import * as THREE from 'three'` in a
`<script type="module">`. There you create the renderer, the camera and the loop. It draws the
place or the effects. For characters, a 3D look is easier and lighter.

## Sets

A set is a scene that also draws the people. Put the drawing of **one** person inside
`<template data-person>`. The app repeats it for each one, in a row:

```html
<style>
  .blob { height: 100%; border-radius: 50%; background: var(--color); }
  .speaking .blob { box-shadow: 0 0 20px var(--color); }
</style>
<template data-person>
  <div class="blob"></div>
</template>
```

- Inside the template you can use everything in the table of looks. Outside, everything in
  the section about scenes, including scripts.
- Do not add `data-people` unless the set has its own place for people. Without it, the user
  chooses in the app where the row goes.
- Styles are **not** private here: they apply to the whole page. Use clear class names.
- Never choose colors at random in the file. The app saves the one of each person.
- To color a picture, use a light one, put an element on top with `background: var(--color)`,
  `mask` with the same picture and `mix-blend-mode: multiply`, and give their parent
  `isolation: isolate`. Write the `data:` URL once, in a CSS variable.

## Entering and leaving

The app creates a `.person` when someone joins. When they leave, it adds the class `leaving`,
waits for the animations of **that same element**, for 1.5 seconds at most, and removes it.
In scenes and sets, replace the animation of `.person` to change this. Looks cannot: their
styles do not reach it.

```css
/* Only the people drawn by this set. Others keep the entrance of the app. */
#stage > .person:has(.blob) { animation: fall 1s backwards; }
#stage > .person.leaving:has(.blob) { animation: launch 1s forwards; }
@keyframes fall {
  from { transform: translateY(calc(var(--y) * -1 - var(--side) * 1.5)); }
}
@keyframes launch {
  to { transform: translateY(calc(var(--y) * -1 - var(--side) * 1.5)); }
}
```

- `#stage` holds the people when nothing has `data-people`. There, `--x` and `--y` are the
  distances from the left and top of the screen, and `--side` is the size of the person. So
  the example above starts and ends just outside the top of the screen.
- With `data-people`, use `.person` instead of `#stage > .person`, and also animate `width`
  from and to `0`, so neighbors slide.
- Everyone already in the channel enters when the page loads. Use `var(--random)` in the delay
  so they do not enter at once.
- `.person` belongs to the entrance and the exit, and `.person > .motion` to the jump. Put
  other movement (floating, tilting, talking) on elements of your own.

## Particles

For a few, use CSS inside the drawing. For trails and bursts, use a script in a scene or a set:

- Add them to one fixed layer behind the people, not inside a person, so they stay behind
  when the person moves: `<div id="sparks">` with `position: absolute; inset: 0; z-index: -1`.
- Find the place with `person.getBoundingClientRect()` and the color with
  `getComputedStyle(person).getPropertyValue('--color')`.
- Animate each one with `element.animate(...)` and remove it in `onfinish`.
- Set a limit for the whole page, such as 200, and create them with one timer for everyone.
- To know when someone starts to speak, compare each `people` event with the previous one.
  Match people with `.person[data-id]`. To follow an entrance or an exit, listen to
  `animationstart` and look at `animationName`.

## The picture in the app

The app takes a picture of each saved design, about 4 seconds after loading it, with sample
people. Two seconds before, some of them start to speak. The design must look finished by
then, without waiting for a click or a long introduction. Looks and sets are also photographed
with a single person, in red (`#f04c4c`), and the app recolors that picture.

## Before you finish

1. Does it work with 1 person, with 10, and with nobody?
2. Is it clear who is speaking, also with several at once?
3. Is the background transparent where it should be?
4. Does it still work when someone leaves while speaking, or joins again right away?
5. Does the exit end in less than 1.5 seconds?
6. Does every endless movement use only `transform` and `opacity`, and every timer wait 33 ms or
   more?
7. Is there any `http://` or `https://` address to load? Only the SVG `xmlns` is allowed.
