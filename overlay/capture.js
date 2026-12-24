/*
 * Shows a design with sample people, for the pictures of the panel. src/capture.rs opens
 * `/capture?kind=...&id=...` in a browser without a window and cuts the tiles, so their
 * places must match the ones there.
 */
import { createFrameHost } from './frame-host.js';

const SCENE = { width: 1920, height: 1080 };
const PORTRAIT = 400;
const SPEAK_AFTER_MS = 2600;
/** The first one must match `Rgb::DRAWING` in src/color.rs. */
const COLORS = ['#f04c4c', '#4c9ef0', '#4cf067', '#f0c74c', '#db4cf0'];

const parameters = new URLSearchParams(location.search);
const kind = parameters.get('kind');
const id = parameters.get('id');

function samplePerson(index, options) {
  return {
    id: String(index + 1),
    name: ['Ana', 'Bruno', 'Carla', 'Diego', 'Elena'][index],
    speaking: false,
    muted: false,
    deafened: false,
    order: index,
    x: 0,
    y: 0,
    size: PORTRAIT,
    tint: COLORS[index],
    jump: false,
    color: false,
    mirror: false,
    look: null,
    idle: { url: '/images/base.png', tinted: true },
    talk: null,
    badge: null,
    ...options,
  };
}

/** Shows a scene of the given size in a part of the page. */
function showTile({ left, top, width, scene, size, people, speakers = [] }) {
  const tile = document.createElement('div');
  tile.style.cssText = `position: absolute; overflow: hidden; transform-origin: 0 0;
    left: ${left}px; top: ${top}px; width: ${size.width}px; height: ${size.height}px;
    transform: scale(${width / size.width})`;
  document.body.append(tile);
  const host = createFrameHost(tile);
  host.show(scene);
  host.update({ layout: 'row', people });
  setTimeout(() => {
    const speaking = people.map((person, index) => ({
      ...person,
      speaking: speakers.includes(index),
    }));
    host.update({ layout: 'row', people: speaking });
  }, SPEAK_AFTER_MS);
}

function showPortraits(scene, look) {
  const size = { width: PORTRAIT + 60, height: PORTRAIT + 60 };
  const people = [samplePerson(0, { look, x: 30, y: 45 })];
  showTile({ left: 0, top: 540, width: PORTRAIT, scene, size, people });
  showTile({ left: PORTRAIT, top: 540, width: PORTRAIT, scene, size, people, speakers: [0] });
}

if (kind === 'look') {
  showPortraits('none', id);
} else {
  const size = 260;
  const people = COLORS.map((_, index) =>
    samplePerson(index, { size, x: 250 + index * 290, y: SCENE.height - size - 16 }),
  );
  showTile({ left: 0, top: 0, width: 960, scene: id, size: SCENE, people, speakers: [0, 3] });
  if (kind === 'set' && !parameters.has('places-people')) showPortraits(id, null);
}
