/*
 * To add an effect: create its module, add it to this list and register its files
 * in `ASSETS` (src/server.rs). Every field except `stylesheet` is optional:
 *
 *   stylesheet              CSS file in this folder. It reacts to the `speaking` and
 *                           `leaving` classes of `.person`.
 *   mount(element)          Runs once, when the person appears.
 *   update(element, person) Runs on every change of the scene.
 */
import badge from './badge.js';
import color from './color.js';
import jump from './jump.js';
import presence from './presence.js';

export const effects = [presence, jump, color, badge];

/** Waits for the styles, so nobody appears without them. */
export function loadEffects() {
  return Promise.all(effects.map((effect) => loadStylesheet(effect.stylesheet)));
}

function loadStylesheet(name) {
  return new Promise((resolve) => {
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    // Scenes run in an isolated frame, which needs CORS even for local files.
    link.crossOrigin = 'anonymous';
    link.href = new URL(name, import.meta.url);
    // A missing effect must not block the overlay.
    link.addEventListener('load', resolve);
    link.addEventListener('error', resolve);
    // First in the document, so the rules of a scene win.
    document.head.prepend(link);
  });
}
