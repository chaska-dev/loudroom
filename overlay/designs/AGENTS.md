# Making designs for Loudroom

**Loudroom** is a Windows app that shows the people of a Discord voice channel in OBS. Its
overlay is a transparent web page. This guide explains how to write designs for it, whether
you are a person or an AI agent asked to "make the overlay look like X".

There are three kinds of design. Scenes and looks are separate, and any look works inside any
scene. A set is both in one file.

| Kind | What it is | Examples |
| --- | --- | --- |
| **Scene** | The place. One per overlay. People are put inside automatically. | A house, a campfire, a spaceship |
| **Look** | How one person is drawn. The app repeats it for each person. | A star, a ghost, a round photo |
| **Set** | Everything in one file: how people are drawn and, optionally, a place. | A star of a different color for each person |

Choose the kind like this:

1. The character has its own way to **enter, leave or throw particles**, or the user wants
   one thing ready to use: write a **set**. Never split it into a scene and a look.
2. Only the drawing of a person changes: write a **look**.
3. Only the place changes: write a **scene**.

## What the app already does

Do not program any of this, and do not ask the user to edit the HTML for it:

- It gives each person a color the first time they appear, and **saves it forever**. The user
  changes it in **People** > **Color**. The design only has to use `var(--color)`.
- In **People**, the user gives anyone another look or their own image, hides them, and changes
  their size and order. With a set too: whoever has a look of their own is not drawn by the set.
- In **Placement**, the user chooses the side of the screen, the direction and the spacing.
- It adds and removes people when they join and leave the channel, and knows who is speaking,
  muted or deafened.

Designs have **no storage**. Do not use `localStorage`, lists of names or settings pages.

## What to deliver

- One self-contained HTML file per design, in UTF-8, of 10 MB at most. Under 200 KB it can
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
- Scripts are removed. Use CSS animations.
- The app also animates people when they enter and leave.
- The app draws its own icon in a corner over muted and deafened people. The user chooses it
  in **Iconos**, so do not draw another one. Closing the eyes or lowering the head is fine.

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
with a single person, with a hue of 0 (red), and the app recolors that picture.

## Before you finish

1. Does it work with 1 person, with 10, and with nobody?
2. Is it clear who is speaking, also with several at once?
3. Is the background transparent where it should be?
4. Does it still work when someone leaves while speaking, or joins again right away?
5. Does the exit end in less than 1.5 seconds?
6. Does every endless movement use only `transform` and `opacity`, and every timer wait 33 ms or
   more?
7. Is there any `http://` or `https://` address to load? Only the SVG `xmlns` is allowed.
