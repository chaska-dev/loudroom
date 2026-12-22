import { effects } from './effects/index.js';

const LEAVE_TIMEOUT_MS = 1500;
/** Fields of a person that become classes, for the styles of effects and designs. */
const STATES = ['speaking', 'muted', 'deafened'];
const elements = new Map();

/**
 * Makes the page match the list, reusing the existing elements.
 *
 * `placement.containerFor(person, current)` returns where the person goes.
 * `placement.drawingFor(person, container)` can return HTML that replaces the images:
 * `{ content: DocumentFragment, isolated: boolean }`.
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
  for (const state of STATES) element.classList.toggle(state, person[state]);

  const { root } = element;
  if (root === element) {
    updateSprite(element.querySelector('.sprite.idle'), person.idle);
    updateSprite(element.querySelector('.sprite.talk'), person.talk);
  } else {
    for (const state of STATES) root.classList.toggle(state, person[state]);
    for (const label of root.querySelectorAll('[data-name]')) label.textContent = person.name;
    const image = (person.speaking && person.talk) || person.idle;
    for (const target of root.querySelectorAll('img[data-image]')) {
      updateSprite(target, image);
      target.style.filter = image.hue ? `hue-rotate(${image.hue}deg)` : '';
    }
  }

  const ownEffects = element.classList.contains('own-effects');
  const options = ownEffects ? { ...person, jump: false, color: false } : person;
  for (const effect of effects) effect.update?.(element, options);
}

/** The color that goes with the person's hue. */
export function personColor(person) {
  return `hsl(${person.hue} 85% 62%)`;
}

function updateSprite(sprite, image) {
  if (!image?.url) {
    sprite.removeAttribute('src');
    return;
  }
  // Setting the same source again would restart animated images.
  if (sprite.getAttribute('src') !== image.url) sprite.src = image.url;
  sprite.style.setProperty('--hue', `${image.hue}deg`);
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
