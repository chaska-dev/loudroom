/*
 * Draws every design at the frame rate chosen in the app. Browsers draw at the rate of the
 * screen, which costs much more and is not seen in a stream. Designs do nothing for this:
 * their animations are held and moved forward from here, all at once.
 */
/** The rate of the browser is left alone from here. */
const FULL_RATE = 60;

/** Animations moved from here, with their own playback rate. */
const held = new Map();
const nativeRequest = window.requestAnimationFrame.bind(window);
const nativeCancel = window.cancelAnimationFrame.bind(window);
let requests = new Map();
let nextRequest = 1;
let currentRate = FULL_RATE;
let timer;
let last = 0;

export function limitFrameRate(rate) {
  if (!rate || rate === currentRate) return;
  currentRate = rate;
  clearInterval(timer);
  if (rate >= FULL_RATE) {
    release();
    return;
  }
  window.requestAnimationFrame = (callback) => {
    requests.set(nextRequest, callback);
    nextRequest += 1;
    return nextRequest - 1;
  };
  window.cancelAnimationFrame = (id) => requests.delete(id);
  last = performance.now();
  timer = setInterval(step, 1000 / rate);
}

function release() {
  window.requestAnimationFrame = nativeRequest;
  window.cancelAnimationFrame = nativeCancel;
  for (const callback of requests.values()) nativeRequest(callback);
  requests = new Map();
  for (const [animation, rate] of held) animation.playbackRate = rate;
  held.clear();
}

function step() {
  const now = performance.now();
  const elapsed = now - last;
  last = now;
  const animations = allAnimations();
  for (const animation of held.keys()) {
    // Finished, or its element is gone.
    if (!animations.has(animation)) held.delete(animation);
  }
  for (const animation of animations) moveForward(animation, elapsed);

  const callbacks = requests;
  requests = new Map();
  for (const callback of callbacks.values()) {
    try {
      callback(now);
    } catch (error) {
      reportError(error);
    }
  }
}

function allAnimations() {
  const animations = new Set(document.getAnimations());
  // Looks draw inside a shadow root, which the list above leaves out.
  for (const figure of document.querySelectorAll('.figure')) {
    for (const animation of figure.shadowRoot?.getAnimations() ?? []) animations.add(animation);
  }
  return animations;
}

function moveForward(animation, elapsed) {
  let rate = held.get(animation);
  if (rate === undefined) {
    if (animation.playState !== 'running' || typeof animation.currentTime !== 'number') return;
    // Without a rate it stands still, but its design can still pause it.
    rate = animation.playbackRate;
    if (!rate) return;
    held.set(animation, rate);
    animation.playbackRate = 0;
    return;
  }
  // Paused, finished or canceled by its design.
  if (animation.playState !== 'running') return;
  const time = animation.currentTime + elapsed * rate;
  const end = animation.effect?.getComputedTiming().endTime ?? 0;
  if (rate > 0 ? time >= end : time <= 0) {
    held.delete(animation);
    animation.playbackRate = rate;
    animation.finish();
  } else {
    animation.currentTime = time;
  }
}
