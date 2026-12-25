/*
 * Draws the looks made with Three.js. One WebGL canvas, never on the page, draws everyone at
 * once, and each person gets their part in a canvas of their own. So a 3D character behaves
 * like any other look: scenes, icons, entrances, jumps and grays work the same.
 * What a character can use is documented in designs/AGENTS.md.
 */
import * as THREE from './three.js';
import { createModel, loadModel } from './model.js';

/** The canvas of a person is larger than their square, so arms and jumps are not cut. */
const MARGIN = 1.5;
const DISTANCE = 4;
const MAX_TILE = 2048;
const MAX_SHEET = 4096;
/** At full rate a browser follows the screen, and 240 frames per second would be a waste. */
const SHORTEST_FRAME_MS = 1000 / 60 - 3;
/** Seconds to go from silence to speech, and back. */
const VOICE_TIME = 0.12;

/** Characters on the page, by canvas. */
const characters = new Map();
/** How each look creates a person, by look. */
const makers = new WeakMap();
let studio;
let isRunning = false;
let last = 0;

/** Looks run as classic scripts, which find these two here. */
let registered;
window.THREE = THREE;
window.loudroom = {
  character(create) {
    registered = create;
  },
};

/** Makes the characters match the list of `{ canvas, person, look }`. Resolves when all are built. */
export async function syncCharacters(entries) {
  const builds = [];
  for (const { canvas, person, look } of entries) {
    if (!makers.has(look)) makers.set(look, prepare(look));
    let character = characters.get(canvas);
    if (!character) {
      character = createCharacter(canvas, look);
      characters.set(canvas, character);
    }
    builds.push(character.show(person));
  }
  if (characters.size && !isRunning) {
    isRunning = true;
    last = performance.now();
    requestAnimationFrame(draw);
  }
  await Promise.all(builds);
}

/** Runs the code of a look once, or reads its model. Resolves to its `create` function. */
async function prepare(look) {
  if (look.model) {
    const model = await loadModel(look.model);
    return (tools) => createModel(model, tools);
  }
  registered = undefined;
  const script = document.createElement('script');
  // Its own scope, so two looks can use the same names.
  script.textContent = `(() => {${look.code}\n})();`;
  document.head.append(script);
  script.remove();
  if (!registered) throw new Error('The look never calls loudroom.character()');
  return registered;
}

function createCharacter(canvas, look) {
  const holder = new THREE.Group();
  const color = new THREE.Color();
  /** Colors keep their object, so materials that use it change by themselves. */
  const options = {};
  let person;
  let actor;
  let shape;
  let voice = 0;
  let isBroken = false;
  let side = 0;
  const observer = new ResizeObserver(([entry]) => {
    side = entry.contentRect.width;
  });
  observer.observe(canvas);

  function readOptions() {
    const values = { ...look.defaults, ...person.options };
    const fixed = {};
    for (const [id, value] of Object.entries(values)) {
      if (typeof value === 'string' && value.startsWith('#')) {
        options[id] = options[id]?.isColor ? options[id].set(value) : new THREE.Color(value);
      } else {
        options[id] = value;
        fixed[id] = value;
      }
    }
    return JSON.stringify(fixed);
  }

  /** Only a new shape needs a new character. */
  async function build() {
    const next = readOptions();
    if (next === shape) return;
    shape = next;
    try {
      const create = await makers.get(look);
      if (shape !== next || !characters.has(canvas)) return;
      clear();
      const root = new THREE.Group();
      holder.add(root);
      const random = Number(randomOf(canvas));
      actor = create({ THREE, root, color, options, random, name: person.name }) ?? {};
      isBroken = false;
    } catch (error) {
      isBroken = true;
      reportError(error);
    }
  }

  function clear() {
    actor?.dispose?.();
    actor = undefined;
    for (const child of [...holder.children]) {
      child.removeFromParent();
      if (!look.model) release(child);
    }
  }

  return {
    canvas,
    holder,
    get side() {
      return actor || isBroken ? Math.min(Math.ceil(side), MAX_TILE) : 0;
    },
    get isBroken() {
      return isBroken;
    },
    color,
    show(next) {
      person = next;
      color.set(person.tint);
      return build();
    },
    update(time, delta) {
      // CSS only moves a flat picture, so a scene asks for the real turn with `--turn`.
      const turn = parseFloat(getComputedStyle(canvas).getPropertyValue('--turn')) || 0;
      holder.rotation.y = (turn * Math.PI) / 180;
      const goal = person.speaking ? 1 : 0;
      voice += Math.max(-delta / VOICE_TIME, Math.min(delta / VOICE_TIME, goal - voice));
      if (!actor?.update) return;
      const { speaking, muted, deafened } = person;
      try {
        actor.update({ time, delta, voice, speaking, muted, deafened });
      } catch (error) {
        // Once is enough: it would fail again in every frame.
        actor.update = undefined;
        reportError(error);
      }
    },
    remove() {
      observer.disconnect();
      characters.delete(canvas);
      clear();
    },
  };
}

function randomOf(canvas) {
  return getComputedStyle(canvas).getPropertyValue('--random') || 0;
}

function release(root) {
  root.traverse((object) => {
    object.geometry?.dispose();
    for (const material of [object.material].flat()) material?.dispose();
  });
}

/** The camera and the lights, shared by everyone. Null without WebGL. */
function openStudio() {
  try {
    const renderer = new THREE.WebGLRenderer({ alpha: true, antialias: true });
    renderer.autoClear = false;
    renderer.setScissorTest(true);
    const scene = new THREE.Scene();
    const room = new THREE.PMREMGenerator(renderer);
    // Without something to reflect, metals would be black.
    scene.environment = room.fromScene(new THREE.RoomEnvironment(), 0.04).texture;
    scene.environmentIntensity = 0.2;
    room.dispose();
    const sun = new THREE.DirectionalLight('#fff4e6', 1.4);
    sun.position.set(-1.4, 2.6, 3);
    // As bright as needed for the front of a character to have its exact color.
    scene.add(new THREE.HemisphereLight('#ffffff', '#8d86a8', 0.87), sun);
    // A square of 1 x 1 at z = 0, with the feet at y = 0, fills the box of the person.
    const angle = (2 * Math.atan(MARGIN / 2 / DISTANCE) * 180) / Math.PI;
    const camera = new THREE.PerspectiveCamera(angle, 1, 0.1, 20);
    camera.position.set(0, 0.95, DISTANCE);
    camera.lookAt(0, 0.5, 0);
    return { renderer, scene, camera, width: 0, height: 0 };
  } catch (error) {
    reportError(error);
    return null;
  }
}

function draw(now) {
  if (now - last < SHORTEST_FRAME_MS) {
    requestAnimationFrame(draw);
    return;
  }
  const delta = Math.min((now - last) / 1000, 0.1);
  last = now;
  for (const character of [...characters.values()]) {
    if (character.canvas.isConnected) character.update(now / 1000, delta);
    else character.remove();
  }
  if (!characters.size) {
    // Nothing to draw until someone comes back.
    isRunning = false;
    return;
  }
  requestAnimationFrame(draw);

  if (studio === undefined) studio = openStudio();
  const visible = [...characters.values()].filter((character) => character.side > 0);
  const drawn = visible.filter((character) => studio && !character.isBroken);
  visible.filter((character) => !drawn.includes(character)).forEach(drawPlain);
  for (const sheet of layOut(drawn)) drawSheet(sheet);
}

/** Shares people out in sheets, one row after another. */
function layOut(list) {
  const sheets = [];
  let sheet;
  let x = 0;
  let y = 0;
  let row = 0;
  for (const character of list.sort((a, b) => b.side - a.side)) {
    const { side } = character;
    if (sheet && x + side > MAX_SHEET) {
      x = 0;
      y += row;
      row = 0;
    }
    if (!sheet || y + side > MAX_SHEET) {
      sheet = { tiles: [], width: 0, height: 0 };
      sheets.push(sheet);
      x = 0;
      y = 0;
      row = 0;
    }
    sheet.tiles.push({ character, x, y, side });
    x += side;
    row = Math.max(row, side);
    sheet.width = Math.max(sheet.width, x);
    sheet.height = Math.max(sheet.height, y + row);
  }
  return sheets;
}

function drawSheet({ tiles, width, height }) {
  const { renderer, scene, camera } = studio;
  if (width > studio.width || height > studio.height) {
    // It only grows, because a new size is slow.
    studio.width = Math.max(width, studio.width);
    studio.height = Math.max(height, studio.height);
    renderer.setSize(studio.width, studio.height, false);
  }
  for (const { character, x, y, side } of tiles) {
    const bottom = studio.height - y - side;
    renderer.setViewport(x, bottom, side, side);
    renderer.setScissor(x, bottom, side, side);
    renderer.clear();
    scene.add(character.holder);
    renderer.render(scene, camera);
    character.holder.removeFromParent();
  }
  for (const { character, x, y, side } of tiles) {
    const context = open(character.canvas, side);
    context.drawImage(renderer.domElement, x, y, side, side, 0, 0, side, side);
  }
}

/** A ball of their color, when there is no WebGL or the look fails. */
function drawPlain({ canvas, side, color }) {
  const context = open(canvas, side);
  context.fillStyle = `#${color.getHexString()}`;
  context.beginPath();
  context.arc(side / 2, side / 2, side / MARGIN / 2.4, 0, 2 * Math.PI);
  context.fill();
}

function open(canvas, side) {
  const context = canvas.getContext('2d');
  if (canvas.width === side && canvas.height === side) context.clearRect(0, 0, side, side);
  else canvas.width = canvas.height = side;
  return context;
}
