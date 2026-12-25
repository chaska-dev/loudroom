/*
 * Turns the preview of the panel into its canvas: people can be selected, moved and resized
 * on top of the real overlay. OBS never loads this file. It covers the whole page, so no
 * click reaches a design.
 */
/** Must match `SAMPLE_PREFIX` in src/scene.rs. */
const SAMPLE_PREFIX = 'sample-';
const SIZE_RANGE = [40, 2000];
/** Sides of the box that each handle moves. The corners go last, over the edges. */
const HANDLES = [
  ['left'],
  ['right'],
  ['top'],
  ['bottom'],
  ['left', 'top'],
  ['right', 'top'],
  ['left', 'bottom'],
  ['right', 'bottom'],
];
/** Half of a handle, in pixels of the page. */
const HALF_HANDLE = 8;
/** A box that shows less than this has no edges to drag, so there is room to move it. */
const SMALL_BOX = 56;

/**
 * `redraw` draws the scene again while someone is dragged along the row. Returns
 * `arrange(people)`, the people with that one under the pointer, `update(scene)`, `fit({ left, top, scale })`, the place of the scene in the page, and
 * `drawn()`, for when the first picture is complete.
 */
export async function createEditor({ empty, samples }, redraw) {
  await loadStylesheet();
  const layer = Object.assign(document.createElement('div'), { id: 'editor' });
  const message = Object.assign(document.createElement('div'), { className: 'message' });
  const button = Object.assign(document.createElement('button'), { textContent: samples });
  message.append(Object.assign(document.createElement('p'), { textContent: empty }), button);
  button.addEventListener('click', () => post({ type: 'samples' }));
  layer.append(message);
  document.body.append(layer);

  const boxes = new Map();
  let scene;
  let view = { left: 0, top: 0, scale: 1 };
  let panel = { selected: '', placedByDesign: false };
  /** What the pointer is changing. It wins over what the app says. */
  let drag;
  /** Someone of the row who was pressed. They move freely, and take the place where they are dropped. */
  let carried;
  let isDrawn = false;

  addEventListener('panel', ({ detail }) => {
    panel = detail;
    draw();
  });
  layer.addEventListener('pointerdown', (event) => {
    if (event.button === 0 && event.target === layer) select('');
  });
  layer.addEventListener('pointermove', move);
  for (const type of ['pointerup', 'pointercancel']) {
    layer.addEventListener(type, () => {
      drag = undefined;
      drop(type === 'pointerup');
    });
  }
  // The keyboard belongs to the panel.
  layer.addEventListener('pointerup', () => post({ type: 'focus' }));
  post({ type: 'ready' });

  function select(id) {
    panel = { ...panel, selected: id };
    post({ type: 'select', id });
    draw();
  }

  function draw() {
    if (!scene) return;
    message.hidden = scene.people.length > 0;
    layer.classList.toggle('movable', scene.layout === 'free');
    layer.classList.toggle('sortable', scene.layout === 'row');
    layer.classList.toggle('carrying', carried?.moved === true);
    // Only the design knows where it puts people.
    const people = panel.placedByDesign
      ? []
      : scene.people.filter((person) => !person.id.startsWith(SAMPLE_PREFIX));
    const present = new Set(people.map((person) => person.id));
    for (const [id, box] of boxes) {
      if (present.has(id)) continue;
      box.remove();
      boxes.delete(id);
      if (drag?.person.id === id) drag = undefined;
      if (carried?.id === id) carried = undefined;
    }
    for (const person of people) {
      if (drag?.person.id === person.id) {
        const { x, y, size } = drag.person;
        Object.assign(person, { x, y, size });
        drag.person = person;
      }
      const box = boxes.get(person.id) ?? createBox(person.id);
      const { x, y } = carried?.moved && carried.id === person.id ? carried : person;
      box.classList.toggle('selected', person.id === panel.selected);
      box.classList.toggle('target', carried?.moved === true && carried.target === person.id);
      box.style.left = `${view.left + x * view.scale}px`;
      box.style.top = `${view.top + y * view.scale}px`;
      box.style.width = box.style.height = `${person.size * view.scale}px`;
      box.style.zIndex = person.order;
      placeHandles(box, person);
    }
  }

  /** Handles outside of the scene stay at its edge, where the pointer can reach them. */
  function placeHandles(box, { x, y, size }) {
    const { width, height } = scene.canvas;
    const beyond = { left: -x, top: -y, right: x + size - width, bottom: y + size - height };
    const hidden = (one, other) => Math.max(beyond[one], 0) + Math.max(beyond[other], 0);
    const visible = size - Math.max(hidden('left', 'right'), hidden('top', 'bottom'));
    box.classList.toggle('small', visible * view.scale < SMALL_BOX);
    for (const [side, distance] of Object.entries(beyond)) {
      box.classList.toggle(`cut-${side}`, distance > 0);
      box.style.setProperty(`--${side}`, `${Math.max(-HALF_HANDLE, distance * view.scale)}px`);
    }
  }

  function createBox(id) {
    const box = Object.assign(document.createElement('div'), { className: 'box' });
    const handles = HANDLES.map((sides) => {
      const kind = sides.length > 1 ? 'corner' : 'edge';
      const className = `handle ${kind} ${sides.join(' ')}`;
      return Object.assign(document.createElement('div'), { className });
    });
    box.append(...handles);
    box.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      const person = scene.people.find((other) => other.id === id);
      if (person && scene.layout === 'row') {
        // Selected when released, because that can open a drawer, which moves the stage.
        layer.setPointerCapture(event.pointerId);
        const { x, y } = person;
        carried = { id, x, y, start: { x, y }, pointer: { x: event.clientX, y: event.clientY } };
        return;
      }
      select(id);
      if (!person) return;
      layer.setPointerCapture(event.pointerId);
      drag = {
        person,
        sides: HANDLES[handles.indexOf(event.target)],
        pointer: { x: event.clientX, y: event.clientY },
        start: { x: person.x, y: person.y, size: person.size },
      };
    });
    boxes.set(id, box);
    layer.append(box);
    return box;
  }

  function carry(event) {
    const right = event.clientX - carried.pointer.x;
    const down = event.clientY - carried.pointer.y;
    // A small shake of the hand is still a click.
    if (!carried.moved && Math.hypot(right, down) < 5) return;
    carried.moved = true;
    carried.x = carried.start.x + right / view.scale;
    carried.y = carried.start.y + down / view.scale;
    const x = (event.clientX - view.left) / view.scale;
    const y = (event.clientY - view.top) / view.scale;
    const distance = (person) =>
      Math.hypot(person.x + person.size / 2 - x, person.y + person.size / 2 - y);
    const people = scene.people.filter((person) => boxes.has(person.id));
    carried.target = people.reduce((best, next) =>
      distance(next) < distance(best) ? next : best,
    ).id;
    draw();
    redraw(scene);
  }

  function drop(isWanted) {
    if (!carried) return;
    const { id, moved, target } = carried;
    carried = undefined;
    if (!moved) {
      if (isWanted) select(id);
      return;
    }
    if (isWanted && target !== id) post({ type: 'order', id, other: target });
    draw();
    redraw(scene);
  }

  function move(event) {
    if (carried) carry(event);
    if (!drag) return;
    const { person, start, pointer } = drag;
    const right = (event.clientX - pointer.x) / view.scale;
    const down = (event.clientY - pointer.y) / view.scale;
    if (drag.sides) {
      const outward = { left: -right, right, top: -down, bottom: down };
      const growth = Math.max(...drag.sides.map((side) => outward[side]));
      person.size = Math.round(clamp(start.size + growth, ...SIZE_RANGE));
      // The opposite corner or edge does not move. An edge grows evenly to both of its ends.
      const grown = person.size - start.size;
      const shift = (first, last) =>
        drag.sides.includes(first) ? grown : drag.sides.includes(last) ? 0 : grown / 2;
      put(person, start.x - shift('left', 'right'), start.y - shift('top', 'bottom'));
      post({ type: 'resize', id: person.id, x: person.x, y: person.y, size: person.size });
    } else {
      put(person, start.x + right, start.y + down);
      post({ type: 'place', id: person.id, x: person.x, y: person.y });
    }
    draw();
  }

  /** Leaves a part of the person inside, so nobody gets lost. The edge cuts the rest. */
  function put(person, x, y) {
    const { width, height } = scene.canvas;
    const inside = partInside(person.size);
    person.x = Math.round(clamp(x, inside - person.size, width - inside));
    person.y = Math.round(clamp(y, inside - person.size, height - inside));
  }

  return {
    arrange(people) {
      if (!carried?.moved) return people;
      const { id, x, y } = carried;
      return people.map((person) => (person.id === id ? { ...person, x, y, carried: true } : person));
    },
    update(next) {
      scene = next;
      draw();
    },
    fit(next) {
      view = next;
      draw();
    },
    drawn() {
      if (!isDrawn) post({ type: 'drawn' });
      isDrawn = true;
    },
  };
}

/** Sends a message to src/panel/live.rs. */
function post(message) {
  window.ipc?.postMessage(JSON.stringify(message));
}

/** Must match `keep_reachable` in src/scene.rs. */
function partInside(size) {
  return Math.max(Math.floor((size * 15) / 100), Math.min(40, Math.floor(size / 2)));
}

function clamp(value, minimum, maximum) {
  return Math.min(Math.max(value, minimum), maximum);
}

function loadStylesheet() {
  return new Promise((resolve) => {
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = new URL('editor.css', import.meta.url);
    link.addEventListener('load', resolve);
    link.addEventListener('error', resolve);
    document.head.append(link);
  });
}
