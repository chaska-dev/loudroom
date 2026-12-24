/*
 * Runs scenes and looks in an isolated frame. They are HTML from anywhere, so they get no
 * access to this page, the app or the network. Everything they need arrives by message.
 */
/** Must match `IMAGE_LOOK` in src/designs.rs. */
const IMAGE_LOOK = 'image';

/**
 * Returns `show(scene)`, which loads a scene or removes it, and `update(state)`. `onDrawn` is
 * called when a scene shows its people for the first time.
 */
export function createFrameHost(container, onDrawn = () => {}) {
  let frame;
  let currentScene = null;
  let isReady = false;
  let latest;
  let isSending = false;
  /** URLs already delivered to the current frame. */
  let delivered = new Set();

  addEventListener('message', (event) => {
    if (!frame || event.source !== frame.contentWindow) return;
    if (event.data?.type === 'drawn') onDrawn();
    if (event.data?.type !== 'ready') return;
    isReady = true;
    delivered = new Set();
    send();
  });

  function show(scene) {
    if (scene === currentScene) return;
    currentScene = scene;
    isReady = false;
    frame?.remove();
    frame = undefined;
    if (!scene) return;
    frame = document.createElement('iframe');
    frame.id = 'frame';
    frame.title = '';
    // Without `allow-same-origin`, the frame has an origin of its own.
    frame.sandbox = 'allow-scripts';
    frame.src = `/scenes/${scene}`;
    container.append(frame);
  }

  function update(state) {
    latest = state;
    send();
  }

  /** Sends only the latest state, together with the files the frame cannot load by itself. */
  async function send() {
    if (isSending || !isReady) return;
    isSending = true;
    while (latest && isReady) {
      const state = latest;
      latest = undefined;
      const target = frame.contentWindow;
      const targetDelivered = delivered;
      const images = await loadMissing(
        state.people.flatMap((person) => [person.idle.url, person.talk?.url, person.badge?.url]),
        targetDelivered,
        (response) => response.blob(),
      );
      const looks = await loadMissing(
        state.people
          .filter((person) => person.look && person.look !== IMAGE_LOOK)
          .map((person) => `/looks/${person.look}`),
        targetDelivered,
        (response) => response.text(),
      );
      if (target !== frame?.contentWindow) {
        // The scene changed while the files were loading.
        latest ??= state;
        continue;
      }
      for (const [url] of [...images, ...looks]) targetDelivered.add(url);
      // An isolated frame has no origin to name here. Only this frame receives the message.
      target.postMessage({ type: 'scene', ...state, images, looks }, '*');
    }
    isSending = false;
  }

  return { show, update };
}

/** Returns `[url, content]` pairs. The content is null when the file is not available. */
function loadMissing(urls, known, read) {
  const missing = [...new Set(urls)].filter((url) => url && !known.has(url));
  return Promise.all(
    missing.map(async (url) => {
      try {
        const response = await fetch(url);
        return [url, response.ok ? await read(response) : null];
      } catch {
        return [url, null];
      }
    }),
  );
}
