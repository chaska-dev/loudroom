/*
 * Runs inside the isolated frame: places people in the scene and draws their looks.
 * What a design can use is documented in designs/AGENTS.md.
 */
import { loadEffects } from './effects/index.js';
import { limitFrameRate } from './frame-rate.js';
import { personColor, renderPeople, whenDrawn } from './people.js';

const imageUrls = new Map();
/** Parsed looks by URL, or null when they are not available. */
const looks = new Map();
/** Three.js is large, so it is only loaded for the first 3D look. */
let threeModule;
const sceneDrawings = new WeakMap();
let ownStage;
let isDrawn = false;

function render({ frameRate, layout, people, ...files }) {
  limitFrameRate(frameRate);
  for (const [url, blob] of files.images) {
    imageUrls.set(url, blob ? URL.createObjectURL(blob) : '');
  }
  for (const [url, html] of files.looks) looks.set(url, html === null ? null : parseLook(html));
  const localPeople = people.map((person) => ({
    ...person,
    idle: localImage(person.idle),
    talk: person.talk && localImage(person.talk),
    badge: person.badge && localImage(person.badge),
  }));

  const containers = findContainers(layout);
  const elements = renderPeople(localPeople, {
    containerFor: (_, current) =>
      containers.includes(current) ? current : leastCrowded(containers),
    drawingFor: (person, container) =>
      person.look ? looks.get(`/looks/${person.look}`) : sceneDrawing(container),
  });
  if (!ownStage?.isConnected) containers.forEach(fitPeople);
  const characters = drawCharacters(localPeople, elements);
  if (!isDrawn) {
    isDrawn = true;
    whenDrawn(characters).then(() => parent.postMessage({ type: 'drawn' }, '*'));
  }

  const detail = localPeople.map((person) => ({
    id: person.id,
    name: person.name,
    speaking: person.speaking,
    muted: person.muted,
    deafened: person.deafened,
    color: personColor(person),
    image: person.idle.url,
  }));
  window.dispatchEvent(new CustomEvent('people', { detail }));
}

/** Resolves when everyone is ready to be drawn. */
function drawCharacters(people, elements) {
  const entries = [];
  for (const person of people) {
    const element = elements.get(person.id);
    const look = element.drawing;
    if (!look?.is3d) continue;
    entries.push({ canvas: element.root.querySelector('canvas'), person, look });
  }
  if (!entries.length) return;
  threeModule ??= import('./three/characters.js');
  return threeModule.then(({ syncCharacters }) => syncCharacters(entries)).catch(reportError);
}

function parseLook(html) {
  const { content } = Object.assign(document.createElement('template'), { innerHTML: html });
  const code = content.querySelector('script[data-character]');
  const model = content.querySelector('script[data-model]');
  if (code || model) return parseCharacter(content, code, model);
  // One copy per person would run the same script many times, so looks only have HTML and CSS.
  for (const script of content.querySelectorAll('script')) script.remove();
  return { content, isolated: true };
}

/** Its scripts are not copied for each person. The code of a 3D look runs only once. */
function parseCharacter(content, code, model) {
  const canvas = document.createElement('canvas');
  canvas.style.cssText = 'position:absolute;left:-25%;top:-25%;width:150%;height:150%';
  const box = document.createElement('div');
  box.style.cssText = 'position:relative;height:100%';
  // Characters react to the voice by themselves, unless they ask for the jump of the app.
  box.toggleAttribute('data-own-effects', !content.querySelector('[data-app-effects]'));
  box.append(canvas);
  const drawing = new DocumentFragment();
  drawing.append(box);
  return {
    content: drawing,
    isolated: true,
    is3d: true,
    code: code?.textContent,
    model: model?.textContent,
    defaults: readDefaults(content.querySelector('script[data-options]')?.textContent),
  };
}

/** The app sends the options of each person. The sample people of a picture have none. */
function readDefaults(json) {
  try {
    const options = JSON.parse(json ?? '[]').map((option) => [
      option.id,
      option.default ?? option.colors?.[0] ?? option.choices?.[0].id ?? option.min ?? false,
    ]);
    return Object.fromEntries(options);
  } catch {
    return {};
  }
}

/** Sets, and some scenes, bring their own drawing for people without a look. */
function sceneDrawing(container) {
  const template =
    container.querySelector(':scope > template[data-person]') ??
    document.querySelector('template[data-person]');
  if (!template) return null;
  if (!sceneDrawings.has(template)) {
    sceneDrawings.set(template, { content: template.content, isolated: false });
  }
  return sceneDrawings.get(template);
}

function localImage(image) {
  return { ...image, url: imageUrls.get(image.url) };
}

function findContainers(layout) {
  const containers = [...document.querySelectorAll('[data-people]')];
  if (containers.length) {
    ownStage?.remove();
    return containers;
  }
  ownStage ??= Object.assign(document.createElement('div'), { id: 'stage' });
  ownStage.classList.toggle('row', layout === 'row');
  if (!ownStage.isConnected) document.body.append(ownStage);
  return [ownStage];
}

function countPeople(container) {
  return container.querySelectorAll(':scope > .person:not(.leaving)').length;
}

function leastCrowded(containers) {
  return containers.reduce((best, next) => (countPeople(next) < countPeople(best) ? next : best));
}

/** Finds the largest size that lets everyone fit in the container. */
function fitPeople(container) {
  const count = countPeople(container);
  if (!count) return;
  // Measured without people, so they do not stretch the container.
  container.style.setProperty('--fit-size', '0px');
  const style = getComputedStyle(container);
  const width =
    container.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
  const height =
    container.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
  const columnGap = parseFloat(style.columnGap) || 0;
  const rowGap = parseFloat(style.rowGap) || 0;
  let best = 0;
  for (let columns = 1; columns <= count; columns += 1) {
    const rows = Math.ceil(count / columns);
    const byWidth = (width - columnGap * (columns - 1)) / columns;
    // A container without its own height only limits the width.
    const byHeight = height > 0 ? (height - rowGap * (rows - 1)) / rows : Infinity;
    best = Math.max(best, Math.min(byWidth, byHeight));
  }
  container.style.setProperty('--fit-size', `${Math.floor(best)}px`);
}

addEventListener('message', (event) => {
  if (event.source === parent && event.data?.type === 'scene') render(event.data);
});
await loadEffects();
parent.postMessage({ type: 'ready' }, '*');
