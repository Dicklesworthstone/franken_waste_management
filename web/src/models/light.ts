/**
 * Outdoor light for every scene: a sky from the Preetham atmospheric-scattering model, the same sky as the image that
 * lights and reflects in the metal, and a sun with soft shadows. One rig, so a machine looks the same wherever it stands.
 */
import * as THREE from "three";
import { Sky } from "three/examples/jsm/objects/Sky.js";

export interface Weather {
  /** Degrees above the horizon. */
  elevation: number;
  /** Degrees clockwise from north (−z) as seen from above. */
  azimuth: number;
  /** Haze in the air: 2 is a clear day, 10 is thick haze. */
  turbidity: number;
  /** Strength of the blue scattering. */
  rayleigh: number;
  /** Strength and direction of the glow round the sun. */
  mie: number;
  mieG: number;
  /** The sun's light, and how much of the sky's light reaches a surface. */
  sun: number;
  sunColor: string;
  sky: number;
  /** Tone-mapping exposure. */
  exposure: number;
  /** How bright the sky itself is drawn, from 0 to 1, without changing the light it casts. */
  dome: number;
}

/** The hour before sunset: long shadows, warm key light, blue fill. */
export const GOLDEN: Weather = {
  elevation: 13,
  azimuth: 222,
  turbidity: 5,
  rayleigh: 1.6,
  mie: 0.006,
  mieG: 0.82,
  sun: 4.6,
  sunColor: "#ffc98f",
  sky: 0.62,
  exposure: 0.62,
  dome: 1,
};
/** Mid-morning under a clear sky: every part can be read. */
export const CLEAR: Weather = {
  elevation: 42,
  azimuth: 148,
  turbidity: 3,
  rayleigh: 1.1,
  mie: 0.004,
  mieG: 0.8,
  sun: 4.2,
  sunColor: "#fff1dc",
  sky: 0.7,
  exposure: 0.55,
  dome: 1,
};
/** Rain cloud: flat grey light and no hard shadows. */
export const OVERCAST: Weather = {
  elevation: 38,
  azimuth: 200,
  turbidity: 18,
  rayleigh: 0.35,
  mie: 0.02,
  mieG: 0.45,
  sun: 0.55,
  sunColor: "#dfe7ee",
  sky: 0.95,
  exposure: 0.42,
  dome: 0.8,
};

export interface Outdoors {
  /** Unit vector towards the sun. */
  readonly sunward: THREE.Vector3;
  readonly sun: THREE.DirectionalLight;
  readonly sky: Sky;
  /** Shadows cover a square of this half-width round a point. */
  shadowAt(x: number, y: number, z: number, half: number): void;
  set(weather: Weather): void;
  /**
   * Resolves once the reflections of the last weather set are made. They are made in a task of their own, the scene's
   * `userData.lit` until then, which `compiled()` (models/shaders.ts) waits for: its shaders depend on them.
   */
  readonly lit: Promise<void>;
  dispose(): void;
}

export function outdoors(renderer: THREE.WebGLRenderer, scene: THREE.Scene, weather: Weather, shadowMap = 2048): Outdoors {
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;

  const sky = new Sky();
  sky.scale.setScalar(9000);
  sky.frustumCulled = false;
  const u = (sky.material as THREE.ShaderMaterial).uniforms as Record<string, THREE.IUniform>;
  // The model's horizon is bright enough to wash out a dark page, so the drawn dome can be dimmed on its own.
  u.dome = { value: 1 };
  const m = sky.material as THREE.ShaderMaterial;
  m.fragmentShader = m.fragmentShader
    .replace("void main() {", "uniform float dome;\nvoid main() {")
    .replace("gl_FragColor = vec4( retColor, 1.0 );", "gl_FragColor = vec4( retColor * dome, 1.0 );");
  scene.add(sky);

  const sun = new THREE.DirectionalLight("#fff", 1);
  sun.castShadow = true;
  sun.shadow.mapSize.set(shadowMap, shadowMap);
  sun.shadow.bias = -0.0003;
  sun.shadow.normalBias = 0.035;
  sun.shadow.radius = 2.5;
  scene.add(sun, sun.target);

  const sunward = new THREE.Vector3(0, 1, 0);
  const centre = new THREE.Vector3();
  let half = 30;
  let env: THREE.WebGLRenderTarget | undefined;
  let lit = Promise.resolve();
  let gone = false;

  const place = () => {
    const c = sun.shadow.camera;
    c.left = c.bottom = -half;
    c.right = c.top = half;
    c.near = 1;
    c.far = half * 8 + 60;
    c.updateProjectionMatrix();
    sun.target.position.copy(centre);
    sun.position.copy(centre).addScaledVector(sunward, half * 4 + 30);
    sun.target.updateMatrixWorld();
  };
  const set = (w: Weather) => {
    const el = THREE.MathUtils.degToRad(w.elevation);
    const az = THREE.MathUtils.degToRad(w.azimuth);
    sunward.set(Math.sin(az) * Math.cos(el), Math.sin(el), -Math.cos(az) * Math.cos(el));
    u.turbidity!.value = w.turbidity;
    u.rayleigh!.value = w.rayleigh;
    u.mieCoefficient!.value = w.mie;
    u.mieDirectionalG!.value = w.mieG;
    (u.sunPosition!.value as THREE.Vector3).copy(sunward);
    renderer.toneMappingExposure = w.exposure;
    sun.color.set(w.sunColor);
    sun.intensity = w.sun;
    scene.environmentIntensity = w.sky;
    u.dome!.value = w.dome;
    place();
    // Drawing them takes a large part of a frame where the scene is being made, so they come in a task of their own.
    lit = scene.userData.lit = lit
      .then(() => new Promise((go) => setTimeout(go, 0)))
      .then(() => reflect(w))
      .catch((error) => console.error("The sky's reflections were not made.", error));
  };
  /** The reflections come from the sky above and earth below, at the light's own brightness. */
  const reflect = (w: Weather) => {
    if (gone) return;
    const el = THREE.MathUtils.degToRad(w.elevation);
    u.dome!.value = 1;
    const studio = new THREE.Scene();
    const dome = sky.clone();
    // A scene drawn as a block on the page hides its sky, and is lit by it all the same.
    dome.visible = true;
    dome.scale.setScalar(900);
    const earth = new THREE.Mesh(new THREE.CircleGeometry(880, 40).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: "#6b5a45" }));
    earth.position.y = -2;
    earth.material.color.multiplyScalar(0.35 + 0.65 * Math.sin(el));
    studio.add(dome, earth);
    const pmrem = new THREE.PMREMGenerator(renderer);
    env?.dispose();
    env = pmrem.fromScene(studio, 0, 0.5, 2000);
    pmrem.dispose();
    earth.geometry.dispose();
    earth.material.dispose();
    scene.environment = env.texture;
    u.dome!.value = w.dome;
  };
  set(weather);

  return {
    sunward,
    sun,
    sky,
    shadowAt(x, y, z, h) {
      centre.set(x, y, z);
      half = h;
      place();
    },
    set,
    get lit() {
      return lit;
    },
    dispose() {
      gone = true;
      env?.dispose();
      sky.geometry.dispose();
      m.dispose();
    },
  };
}
