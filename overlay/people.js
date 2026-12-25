import { effects } from './effects/index.js';

const LEAVE_TIMEOUT_MS = 1500;
/** Fields of a person that become classes, for the styles of effects and designs. */
const STATES = ['speaking', 'muted', 'deafened'];
const SVG = 'http://www.w3.org/2000/svg';
/** Main color of base.png. Must match `Rgb::BASE` in src/color.rs. */
const BASE_RED = [240, 72, 84];
const elements = new Map();

/**
 * Makes the page match the list, reusing the existing elements.
 *
 * `placement.containerFor(person, current)` returns where the person goes.
 * `placement.drawingFor(person, container)` can return HTML that replaces the images:
 * `{ content: DocumentFragment, isolated: boolean }`. Returns the element of each person.
 */
export function renderPeople(people, placement) {
  const present = new Set(people.map((person) => person.id));
  for (const [id, element] of elements) {
    if (!present.has(id)) {
      elements.delete(id);
      removePerson(element);
    }
  }
  for (const person of people) {
    let element = elements.get(person.id);
    if (!element) {
      element = createPerson(person);
      elements.set(person.id, element);
    }
    const container = placement.containerFor(person, element.parentElement);
    draw(element, placement.drawingFor?.(person, container) ?? null);
    if (element.parentElement !== container) container.append(element);
    updatePerson(element, person);
  }
  return elements;
}

/** Resolves when the images of everyone are on screen. `others` is what else must be ready. */
export async function whenDrawn(others) {
  const images = [...elements.values()].flatMap((element) => [
    ...element.root.querySelectorAll('img[src]'),
  ]);
  await Promise.allSettled([others, ...images.map((image) => image.decode())]);
  // The first frame draws it, and the second one starts when it is done.
  await new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(resolve));
  });
}

function createPerson(person) {
  const element = document.createElement('div');
  element.className = 'person';
  element.dataset.id = person.id;
  element.style.setProperty('--random', randomFrom(person.id));
  const motion = document.createElement('div');
  motion.className = 'motion';
  element.append(motion);
  for (const effect of effects) effect.mount?.(element);
  return element;
}

/** Always the same number from 0 to 1 for the same person. */
function randomFrom(id) {
  let hash = 7;
  for (const character of id) hash = (hash * 31 + character.charCodeAt(0)) % 9973;
  return (hash / 9973).toFixed(3);
}

/** Replaces what represents the person, only when it is different. */
function draw(element, drawing) {
  if (element.drawing === drawing) return;
  element.drawing = drawing;
  const motion = element.querySelector(':scope > .motion');
  element.classList.toggle(
    'own-effects',
    Boolean(drawing?.content.querySelector('[data-own-effects]')),
  );
  if (!drawing) {
    motion.replaceChildren(createSprite('idle'), createSprite('talk'));
    element.root = element;
    return;
  }
  const figure = document.createElement('div');
  figure.className = 'figure';
  motion.replaceChildren(figure);
  const content = document.importNode(drawing.content, true);
  if (!drawing.isolated) {
    figure.append(content);
    element.root = figure;
    return;
  }
  // A look keeps its styles to itself, so any look works inside any scene.
  const shadow = figure.attachShadow({ mode: 'open' });
  const root = document.createElement('div');
  root.style.height = '100%';
  root.append(content);
  shadow.append(root);
  element.root = root;
}

function createSprite(kind) {
  const sprite = document.createElement('img');
  sprite.className = `sprite ${kind}`;
  sprite.alt = '';
  return sprite;
}

function updatePerson(element, person) {
  element.title = person.name;
  element.style.setProperty('--order', person.order);
  element.style.setProperty('--size', `${person.size}px`);
  element.style.setProperty('--x', `${person.x}px`);
  element.style.setProperty('--y', `${person.y}px`);
  element.style.setProperty('--color', personColor(person));
  element.classList.toggle('has-talk', person.talk !== null);
  element.classList.toggle('mirrored', person.mirror);
  // Only in the preview, while someone is dragged along the row.
  element.classList.toggle('carried', person.carried === true);
  for (const state of STATES) element.classList.toggle(state, person[state]);

  const { root } = element;
  if (root === element) {
    for (const [kind, image] of [['idle', person.idle], ['talk', person.talk]]) {
      const sprite = element.querySelector(`.sprite.${kind}`);
      updateSprite(sprite, image);
      sprite.style.setProperty('--tint', image?.tinted ? tint(element, person) : 'grayscale(0)');
    }
  } else {
    for (const state of STATES) root.classList.toggle(state, person[state]);
    for (const label of root.querySelectorAll('[data-name]')) label.textContent = person.name;
    const image = (person.speaking && person.talk) || person.idle;
    for (const target of root.querySelectorAll('img[data-image]')) {
      updateSprite(target, image);
      target.style.filter = image.tinted ? tint(root, person) : '';
    }
  }

  const ownEffects = element.classList.contains('own-effects');
  const options = ownEffects ? { ...person, jump: false, color: false } : person;
  for (const effect of effects) effect.update?.(element, options);
}

/** Color of the person, as `#rrggbb`. */
export function personColor(person) {
  return person.tint;
}

/**
 * Turns the red of the base image into the color of the person, and returns the filter. Its
 * shades follow, while whites, grays and blacks stay. Same as `Rgb::matrix` in src/color.rs.
 */
function tint(root, person) {
  const id = `tint-${person.id}`;
  let matrix = root.querySelector(':scope > svg.tint feColorMatrix');
  if (!matrix) {
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('class', 'tint');
    svg.style.cssText = 'position:absolute;width:0;height:0';
    const filter = document.createElementNS(SVG, 'filter');
    filter.id = id;
    filter.setAttribute('color-interpolation-filters', 'sRGB');
    matrix = document.createElementNS(SVG, 'feColorMatrix');
    filter.append(matrix);
    svg.append(filter);
    root.append(svg);
  }
  const target = [1, 3, 5].map((start) => parseInt(person.tint.slice(start, start + 2), 16));
  const strength = 1 / (BASE_RED[0] - (BASE_RED[1] + BASE_RED[2]) / 2);
  const rows = target.map((channel, row) => {
    const change = (channel - BASE_RED[row]) * strength;
    const weights = [change, -change / 2, -change / 2];
    weights[row] += 1;
    return `${weights.map((weight) => weight.toFixed(4)).join(' ')} 0 0`;
  });
  matrix.setAttribute('values', `${rows.join(' ')} 0 0 0 1 0`);
  return `url("#${id}")`;
}

function updateSprite(sprite, image) {
  if (!image?.url) {
    sprite.removeAttribute('src');
    return;
  }
  // Setting the same source again would restart animated images.
  if (sprite.getAttribute('src') !== image.url) sprite.src = image.url;
}

async function removePerson(element) {
  element.classList.remove('speaking');
  element.classList.add('leaving');
  // The timeout covers animations that never finish, such as in a hidden source.
  await Promise.race([
    Promise.allSettled(element.getAnimations().map((animation) => animation.finished)),
    new Promise((resolve) => setTimeout(resolve, LEAVE_TIMEOUT_MS)),
  ]);
  element.remove();
}
