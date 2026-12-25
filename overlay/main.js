import { loadEffects } from './effects/index.js';
import { createFrameHost } from './frame-host.js';
import { limitFrameRate } from './frame-rate.js';
import { renderPeople, whenDrawn } from './people.js';

const RECONNECT_DELAY_MS = 1000;
const scene = document.querySelector('#scene');
const stage = document.querySelector('#stage');
const frameHost = createFrameHost(scene, () => editor?.drawn());
const placement = { containerFor: () => stage };
// The panel opens this page with its own texts. OBS opens it without them.
const texts = Object.fromEntries(new URLSearchParams(location.search));
const isPreview = 'empty' in texts;
let editor;
let currentBuild;

function handleMessage(message) {
  if (message.build) {
    // Scene changes never reload the page. Only an updated app does.
    if (currentBuild && currentBuild !== message.build) location.reload();
    currentBuild = message.build;
    return;
  }
  renderScene(message);
}

function renderScene(state) {
  const { canvas, frameRate, layout, frame } = state;
  limitFrameRate(frameRate);
  scene.style.width = `${canvas.width}px`;
  scene.style.height = `${canvas.height}px`;
  stage.classList.toggle('row', layout === 'row');
  fitScene();
  frameHost.show(frame);
  drawPeople(state);
  editor?.update(state);
  if (editor && !frame) whenDrawn().then(editor.drawn);
}

function drawPeople({ frameRate, layout, frame, people }) {
  const arranged = editor?.arrange(people) ?? people;
  // With a scene or a look, the people live inside the frame.
  frameHost.update({ frameRate, layout, people: arranged });
  renderPeople(frame ? [] : arranged, placement);
}

/** Fits the scene in the viewport. The scale is 1 when OBS uses the same size. */
function fitScene() {
  const { offsetWidth: width, offsetHeight: height } = scene;
  if (!width || !height) return;
  const scale = Math.min(innerWidth / width, innerHeight / height);
  const left = (innerWidth - width * scale) / 2;
  const top = (innerHeight - height * scale) / 2;
  scene.style.transform = `translate(${left}px, ${top}px) scale(${scale})`;
  editor?.fit({ left, top, scale });
}

function connect() {
  const socket = new WebSocket(`ws://${location.host}/ws`);
  socket.addEventListener('message', (event) => handleMessage(JSON.parse(event.data)));
  socket.addEventListener('close', () => {
    // Without the app there is no way to know who is still present.
    frameHost.update({ layout: 'row', people: [] });
    renderPeople([], placement);
    setTimeout(connect, RECONNECT_DELAY_MS);
  });
}

addEventListener('resize', fitScene);
await loadEffects();
if (isPreview) editor = await (await import('./editor.js')).createEditor(texts, drawPeople);
connect();
