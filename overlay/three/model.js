/*
 * Models imported from a .glb file, for example made in Blender. src/models.rs reads the file
 * first and writes its options: what is painted, which parts are seen and which animations
 * go with each state.
 */
import * as THREE from './three.js';

/** Largest size of a model, in squares of the person. */
const HEIGHT = 0.96;
const WIDTH = 1.15;
const FADE = 0.2;

/** `data` is the file in base64. */
export async function loadModel(data) {
  const bytes = Uint8Array.from(atob(data.trim()), (character) => character.charCodeAt(0));
  const loader = new THREE.GLTFLoader();
  loader.register((parser) => {
    // The usual one downloads its pictures, and designs have no network.
    parser.textureLoader = new THREE.TextureLoader(parser.options.manager);
    return { name: 'loudroom-pictures' };
  });
  const { scene, animations, parser } = await loader.parseAsync(bytes.buffer, '');
  const materials = new Map();
  scene.traverse((object) => {
    for (const material of [object.material].flat()) {
      const index = material && parser.associations.get(material)?.materials;
      if (index !== undefined) materials.set(material, index);
    }
  });
  return { scene, animations, materials, frame: measure(scene) };
}

/** How to move and scale the model, so it stands in the square of the person. */
function measure(scene) {
  scene.updateMatrixWorld(true);
  const box = new THREE.Box3().setFromObject(scene, true);
  const size = box.getSize(new THREE.Vector3());
  const center = box.getCenter(new THREE.Vector3());
  const scale = Math.min(HEIGHT / size.y, WIDTH / Math.max(size.x, size.z));
  return {
    scale: Number.isFinite(scale) ? scale : 1,
    offset: new THREE.Vector3(-center.x, -box.min.y, -center.z),
  };
}

export function createModel({ scene, animations, materials, frame }, { root, color, options, random }) {
  const body = THREE.cloneSkeleton(scene);
  const own = new Map();
  body.traverse((object) => {
    const [group, choice] = splitName(object.userData.name);
    if (choice && options[`part-${group}`] !== undefined) {
      object.visible = options[`part-${group}`] === choice;
    }
    if (!object.isMesh) return;
    // Bones can take a mesh far from the place where it was measured.
    object.frustumCulled = false;
    const paint = (material) => {
      if (!own.has(material)) own.set(material, paintedCopy(material, materials.get(material)));
      return own.get(material);
    };
    object.material = Array.isArray(object.material)
      ? object.material.map(paint)
      : paint(object.material);
  });

  function paintedCopy(material, index) {
    const copy = material.clone();
    if (!copy.color || index === undefined) return copy;
    if (options.tint === String(index)) copy.color = color;
    else if (options[`material-${index}`]) copy.color = options[`material-${index}`];
    return copy;
  }

  body.position.copy(frame.offset);
  const pivot = new THREE.Group();
  pivot.scale.setScalar(frame.scale);
  pivot.rotation.y = ((options.turn ?? 0) * Math.PI) / 180;
  pivot.add(body);
  root.add(pivot);

  const mixer = new THREE.AnimationMixer(body);
  const clips = {};
  for (const state of ['quiet', 'talk', 'muted']) {
    const clip = animations[Number(options[`clip-${state}`])];
    if (options[`clip-${state}`] !== 'none' && clip) clips[state] = mixer.clipAction(clip);
  }
  let current;
  function play(action) {
    if (action === current) return;
    current?.fadeOut(FADE);
    action?.reset().fadeIn(FADE).play();
    current = action;
  }
  play(clips.quiet);
  // So people do not move in sync.
  mixer.update(random * 5);

  let bow = 0;
  return {
    update({ time, delta, voice, speaking, muted }) {
      const isMuted = muted && !speaking;
      play((speaking && clips.talk) || (isMuted && clips.muted) || clips.quiet);
      mixer.update(delta);
      // Without an animation for a state, the whole body tells it.
      const energy = clips.talk ? 0 : voice;
      const beat = Math.abs(Math.sin(time * 9 + random * 6));
      root.position.y = beat * 0.07 * energy;
      root.scale.set(1 + (0.5 - beat) * 0.06 * energy, 1 + (beat - 0.5) * 0.08 * energy, 1);
      root.rotation.z = Math.sin(time * 4.5 + random * 6) * 0.06 * energy;
      const goal = isMuted && !clips.muted ? 0.22 : 0;
      bow += (goal - bow) * Math.min(delta * 8, 1);
      root.rotation.x = bow;
    },
    dispose() {
      mixer.stopAllAction();
      mixer.uncacheRoot(body);
      for (const material of own.values()) material.dispose();
    },
  };
}

/** Parts to choose from are called `group:choice`. Blender adds `.001` to repeated names. */
function splitName(name = '') {
  const [group, choice] = name.replace(/\.\d+$/, '').split(':');
  return [group.trim(), choice?.trim()];
}
