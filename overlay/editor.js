/*
 * Turns the preview of the panel into its canvas: people can be selected, moved and resized
 * on top of the real overlay. OBS never loads this file. It covers the whole page, so no
 * click reaches a design.
 */
/** Must match `SAMPLE_PREFIX` in src/scene.rs. */
const SAMPLE_PREFIX = 'sample-';
const SIZE_RANGE = [40, 2000];

/**
 * Returns `update(scene)`, `fit({ left, top, scale })`, the place of the scene in the page, and
 * `drawn()`, for when the first picture is complete.
 */
export async function createEditor({ empty, samples }) {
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
    }
    for (const person of people) {
      if (drag?.person.id === person.id) {
        Object.assign(person, { x: drag.person.x, y: drag.person.y, size: drag.person.size });
        drag.person = person;
      }
      const box = boxes.get(person.id) ?? createBox(person.id);
      box.classList.toggle('selected', person.id === panel.selected);
      box.style.left = `${view.left + person.x * view.scale}px`;
      box.style.top = `${view.top + person.y * view.scale}px`;
      box.style.width = box.style.height = `${person.size * view.scale}px`;
      box.style.zIndex = person.order;
    }
  }

  function createBox(id) {
    const box = Object.assign(document.createElement('div'), { className: 'box' });
    const corner = Object.assign(document.createElement('div'), { className: 'corner' });
    box.append(corner);
    box.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      select(id);
      const person = scene.people.find((other) => other.id === id);
      if (!person || scene.layout !== 'free') return;
      layer.setPointerCapture(event.pointerId);
      drag = {
        person,
        resizes: event.target === corner,
        pointer: { x: event.clientX, y: event.clientY },
        start: { x: person.x, y: person.y, size: person.size },
      };
    });
    boxes.set(id, box);
    layer.append(box);
    return box;
  }

  function move(event) {
    if (!drag) return;
    const { person, start, pointer } = drag;
    const right = (event.clientX - pointer.x) / view.scale;
    const down = (event.clientY - pointer.y) / view.scale;
    if (drag.resizes) {
      person.size = Math.round(clamp(start.size + Math.max(right, down), ...SIZE_RANGE));
      post({ type: 'resize', id: person.id, size: person.size });
    } else {
      // Half of the person stays inside, so nobody gets lost.
      const half = person.size / 2;
      const { width, height } = scene.canvas;
      person.x = Math.round(clamp(start.x + right, -half, width - half));
      person.y = Math.round(clamp(start.y + down, -half, height - half));
      post({ type: 'place', id: person.id, x: person.x, y: person.y });
    }
    draw();
  }

  return {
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
