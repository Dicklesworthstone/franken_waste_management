/**
 * Woods of thousands. A grown tree has thousands of triangles, and from a few hundred metres off nearly all of them are
 * smaller than a pixel. So each species' own tree is photographed once from 64 sides, on the graphics card: its colors,
 * the way every leaf cluster faces and how far forward it stands. A tree in the wood is then one rectangle that looks up
 * the three nearest views. Because each pixel knows its depth and its slope, neighbouring crowns grow into each other,
 * the sun lights them and they shade one another and themselves the way the full trees do.
 *
 * Metres, y up. The group the trees stand in may be moved and scaled evenly, but not turned.
 */
import * as THREE from "three";
import { SPECIES, type Species } from "./species";
import { type ForestOptions, leafLight, makeTree, model } from "./trees";
import { atOnce, shadersReady, slowly } from "./slowly";

/** Views along one side of the sheet, and how far above the horizon the lowest are taken from. */
const FRAMES = 8;
const SHARED = `const float FRAMES = ${FRAMES}.;
const float LOW = 0.12;
/* The views cover the sky as the four faces of a pyramid folded out flat. */
vec3 dSide(vec2 cell) {
  vec2 o = cell / (FRAMES - 1.) * 2. - 1.;
  vec2 p = vec2(o.x + o.y, o.x - o.y) * .5;
  return normalize(vec3(p.x, 1. + LOW - abs(p.x) - abs(p.y), p.y));
}
vec3 dAcross(vec3 f) { return normalize(vec3(f.z, 0., -f.x)); }`;

/** The tree that is photographed. `prepareTrees` with these gets it ready ahead of time. */
export const DISTANT = { seed: 4, variants: 1, lod: "mid", small: true } as const satisfies ForestOptions;

interface Pictures {
  /** Color, and which way the surface faces with how far forward it stands; both times cover, which is in alpha. */
  colour: THREE.Texture;
  form: THREE.Texture;
  /** Metres: height of the middle, half the width, half the height, and the radius of the whole. */
  size: THREE.Vector4;
}

function* picturing(renderer: THREE.WebGLRenderer, species: Species, px: number): Generator<void, Pictures> {
  const tree = model(species, DISTANT);
  const size = new THREE.Vector4();
  {
    let [low, high, wide] = [Infinity, -Infinity, 0];
    const every = (fn: (x: number, y: number, z: number) => void) => {
      for (const g of [tree.wood, tree.leaf]) {
        const p = g.getAttribute("position");
        for (let i = 0; i < p.count; i++) fn(p.getX(i), p.getY(i), p.getZ(i));
      }
    };
    every((x, y, z) => {
      low = Math.min(low, y);
      high = Math.max(high, y);
      wide = Math.max(wide, x * x + z * z);
    });
    const mid = (low + high) / 2;
    let far = 0;
    every((x, y, z) => (far = Math.max(far, x * x + (y - mid) ** 2 + z * z)));
    size.set(mid, Math.sqrt(wide), (high - low) / 2, Math.sqrt(far));
  }
  const film = (wood: boolean) =>
    new THREE.ShaderMaterial({
      glslVersion: THREE.GLSL3,
      side: THREE.DoubleSide,
      vertexColors: true,
      blending: THREE.NoBlending,
      defines: { ...(wood ? { WOOD: "" } : {}), ...(SPECIES[species].conifer ? { NEEDLES: "" } : {}) },
      uniforms: { map: { value: wood ? tree.map : tree.clump }, uBark: { value: tree.bark }, uTree: { value: size } },
      vertexShader: `${SHARED}
uniform vec4 uTree; out vec2 vAt; out vec4 vTint; out vec3 vForm;
void main() {
  vec2 cell = vec2(float(gl_InstanceID % ${FRAMES}), float(gl_InstanceID / ${FRAMES}));
  vec3 f = dSide(cell), r = dAcross(f), u = cross(f, r), q = position - vec3(0., uTree.x, 0.);
  float deep = dot(q, f) / uTree.w;
  vAt = uv;
#ifdef WOOD
  vTint = color;
#else
  vTint = vec4(color, 1.);
#endif
  vForm = vec3(dot(normal, r), dot(normal, u), deep);
  gl_Position = vec4((cell + .5 + .48 * vec2(dot(q, r) / uTree.y, dot(q, u) / uTree.w)) / FRAMES * 2. - 1., -.9 * deep, 1.);
}`,
      fragmentShader: `layout(location = 0) out vec4 oColour; layout(location = 1) out vec4 oForm;
in vec2 vAt; in vec4 vTint; in vec3 vForm; uniform sampler2D map; uniform vec3 uBark;
void main() {
  vec4 c = texture(map, vAt);
#ifdef WOOD
  c.rgb = mix(uBark, c.rgb, vTint.a);
#else
  float least = .5;
#ifdef NEEDLES
  /* Needles are finer than a pixel here, so they cover a share of its samples. */
  least = .06 + .88 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715))));
#endif
  if (c.a < least) discard;
#endif
  oColour = vec4(c.rgb * vTint.rgb, 1.);
  oForm = vec4(vec3(vForm.xy / max(1., length(vForm.xy)), vForm.z) * .5 + .5, 1.);
}`,
    });
  // Taken at twice the size. Cover comes out of averaging four samples, and colors come out weighted by it.
  const target = (finished: boolean) => {
    const w = px * FRAMES * (finished ? 1 : 2);
    const filter = finished ? THREE.LinearFilter : THREE.NearestFilter;
    const t = new THREE.WebGLRenderTarget(w, w, { count: 2, depthBuffer: !finished, generateMipmaps: finished, minFilter: finished ? THREE.LinearMipmapLinearFilter : filter, magFilter: filter });
    t.textures[0]!.colorSpace = THREE.SRGBColorSpace;
    return t;
  };
  const [raw, done] = [target(false), target(true)];
  const scene = new THREE.Scene();
  const parts = [new THREE.InstancedMesh(tree.wood, film(true), FRAMES * FRAMES), new THREE.InstancedMesh(tree.leaf, film(false), FRAMES * FRAMES)];
  for (const m of parts) m.frustumCulled = false;
  scene.add(...parts);
  const halve = new THREE.ShaderMaterial({
    glslVersion: THREE.GLSL3,
    depthTest: false,
    depthWrite: false,
    blending: THREE.NoBlending,
    defines: { SIDE: px * 2, SHUT: "0.9" },
    uniforms: { map: { value: raw.textures[0] }, form: { value: raw.textures[1] } },
    vertexShader: "void main() { gl_Position = vec4(position.xy, 0., 1.); }",
    fragmentShader: `layout(location = 0) out vec4 oColour; layout(location = 1) out vec4 oForm; uniform sampler2D map; uniform sampler2D form;
vec4 four(sampler2D t) { ivec2 p = ivec2(gl_FragCoord.xy) * 2; return (texelFetch(t, p, 0) + texelFetch(t, p + ivec2(1, 0), 0) + texelFetch(t, p + ivec2(0, 1), 0) + texelFetch(t, p + 1, 0)) * .25; }
void main() {
  oColour = four(map);
  oForm = four(form);
  if (oForm.a == 0.) return;
  /* Sprays shade the ones behind them more finely than a shadow map can hold. How much stands in front, all around: */
  ivec2 p = ivec2(gl_FragCoord.xy) * 2, cell = p / SIDE * SIDE;
  float own = oForm.b / oForm.a, shut = 0.;
  for (int i = 0; i < 20; i++) {
    float a = float(i) * 2.39996, r = (2. + float(i)) * float(SIDE) / 256.;
    vec4 n = texelFetch(form, clamp(p + ivec2(vec2(cos(a), sin(a)) * r), cell, cell + SIDE - 1), 0);
    shut += n.a * clamp((n.b - own) * float(SIDE) * .5 / r, 0., 1.);
  }
  oColour.rgb *= 1. - SHUT * shut / 20.;
}`,
  });
  const sheet = new THREE.Mesh(new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)), halve);
  sheet.frustumCulled = false;
  const flat = new THREE.Scene().add(sheet);
  const cam = new THREE.Camera();
  {
    // Its shaders are built, each for the picture it draws into, before anything is drawn with them.
    const was = { target: renderer.getRenderTarget(), tone: renderer.toneMapping };
    renderer.toneMapping = THREE.NoToneMapping;
    renderer.setRenderTarget(raw);
    const started = renderer.compile(scene, cam);
    renderer.setRenderTarget(done);
    for (const m of renderer.compile(flat, cam)) started.add(m);
    renderer.setRenderTarget(was.target);
    renderer.toneMapping = was.tone;
    yield* shadersReady(renderer, started);
  }
  const was = {
    target: renderer.getRenderTarget(), auto: renderer.shadowMap.autoUpdate, tone: renderer.toneMapping, clear: renderer.autoClear,
    colour: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(),
  };
  renderer.shadowMap.autoUpdate = false;
  renderer.toneMapping = THREE.NoToneMapping;
  renderer.autoClear = true;
  renderer.setClearColor(0, 0);
  renderer.setRenderTarget(raw);
  renderer.render(scene, cam);
  renderer.setRenderTarget(done);
  renderer.render(flat, cam);
  renderer.setRenderTarget(was.target);
  renderer.shadowMap.autoUpdate = was.auto;
  renderer.toneMapping = was.tone;
  renderer.autoClear = was.clear;
  renderer.setClearColor(was.colour, was.alpha);
  raw.dispose();
  halve.dispose();
  sheet.geometry.dispose();
  for (const m of parts) {
    m.dispose();
    (m.material as THREE.Material).dispose();
    // The page keeps the shape; the graphics card has no more use for it.
    m.geometry.dispose();
  }
  return { colour: done.textures[0]!, form: done.textures[1]!, size };
}
const albums = new WeakMap<THREE.WebGLRenderer, Map<string, Pictures>>();
const albumOf = (renderer: THREE.WebGLRenderer) => {
  let album = albums.get(renderer);
  if (!album) albums.set(renderer, (album = new Map()));
  return album;
};
const taking = new WeakMap<THREE.WebGLRenderer, Map<string, Promise<void>>>();
/** Takes one species' pictures between frames, for a wood that will want them at `px` pixels a view. */
export function prepareDistant(renderer: THREE.WebGLRenderer, species: Species, px: number): Promise<void> {
  const id = `${species}:${px}`;
  if (albumOf(renderer).has(id)) return Promise.resolve();
  let jobs = taking.get(renderer);
  if (!jobs) taking.set(renderer, (jobs = new Map()));
  let job = jobs.get(id);
  if (!job)
    jobs.set(
      id,
      (job = slowly(picturing(renderer, species, px)).then((pictures) => {
        jobs.delete(id);
        const album = albumOf(renderer);
        // Taken meanwhile by a wood that couldn't wait.
        if (album.has(id)) for (const t of [pictures.colour, pictures.form]) t.dispose();
        else album.set(id, pictures);
      })),
    );
  return job;
}

/** What a wood adds: how far each tree has come up, 0 to 1, and what happens to its color. */
export interface Distance {
  /** Pixels to one view. */
  px: number;
  uniforms?: Record<string, THREE.IUniform>;
  /** GLSL for the vertex shader: what `rise` needs, and an expression. */
  rise?: [declare: string, value: string];
  /** GLSL for the fragment shader: declarations, and statements that change `diffuseColor.rgb`. `vTree.xyz` is where the tree stands. */
  shade?: [declare: string, code: string];
  /** Changes the material's roughness: statements on `roughnessFactor`. */
  finish?: string;
  /** Tells one use of this from another in the same picture. */
  key: string;
}
/**
 * The rectangle and materials for an `InstancedMesh` of one species. Instances stand at their foot, scaled from the
 * species' own size.
 */
export function distant(renderer: THREE.WebGLRenderer, species: Species, o: Distance): { geometry: THREE.BufferGeometry; lit: THREE.MeshStandardMaterial; depth: THREE.MeshDepthMaterial } {
  const album = albumOf(renderer);
  const id = `${species}:${o.px}`;
  let pictures = album.get(id);
  if (!pictures) album.set(id, (pictures = atOnce(picturing(renderer, species, o.px))));
  const s = SPECIES[species];
  const uniforms = { uTree: { value: pictures.size }, uColour: { value: pictures.colour }, uForm: { value: pictures.form }, ...o.uniforms };
  const [riseNeeds, rise] = o.rise ?? ["", "1."];
  const [shadeNeeds, shade] = o.shade ?? ["", ""];

  const varyings = `varying vec4 vSideA; varying vec4 vSideB; varying vec4 vSideC;
flat varying vec3 vCell; flat varying vec2 vShare; flat varying vec3 vTurn; flat varying vec4 vTree; flat varying vec3 vCast;`;
  const vertex = (shader: { vertexShader: string }, shadow: boolean) => {
    shader.vertexShader = shader.vertexShader
      .replace(
        "#include <common>",
        `#include <common>
${SHARED}
${varyings}
uniform vec4 uTree;
${riseNeeds}
/* Where a point of the rectangle falls in one view, and how that slides for what stands forward of the middle. */
vec4 dOn(vec2 cell, vec3 q, vec3 d) {
  vec3 f = dSide(cell), r = dAcross(f), u = cross(f, r);
  float k = 1. / max(dot(d, f), .3);
  q -= d * dot(q, f) * k;
  return vec4(dot(q, r) / uTree.y + 1.04166667, dot(q, u) / uTree.w + 1.04166667, dot(d, r) * k * uTree.w / uTree.y, dot(d, u) * k) * .48;
}`,
      )
      .replace(
        "#include <begin_vertex>",
        `mat4 dM = modelMatrix * instanceMatrix;
float dRise = ${rise};
vec3 dEye = projectionMatrix[2][3] == 0. ? vec3(viewMatrix[0][2], viewMatrix[1][2], viewMatrix[2][2]) : cameraPosition - (dM * vec4(0., uTree.x, 0., 1.)).xyz;
vec3 d = normalize(inverse(mat3(dM)) * dEye);
vec3 dX = normalize(vec3(d.z + 1e-5, 0., -d.x)), dY = cross(d, dX);
vec3 q = dX * position.x * uTree.y + dY * position.y * min(uTree.w, uTree.z * length(d.xz) + uTree.y * abs(d.y));
vec3 transformed = (vec3(0., uTree.x, 0.) + q) * dRise;
{
  vec2 p = d.xz * (1. + LOW) / (abs(d.x) + abs(d.z) + max(d.y, 0.));
  p /= max(1., abs(p.x) + abs(p.y));
  vec2 o = (vec2(p.x + p.y, p.x - p.y) * .5 + .5) * (FRAMES - 1.);
  vec2 cell = min(floor(o), FRAMES - 2.), g = o - cell;
  float side = step(g.y, g.x);
  vCell = vec3(cell, side);
  vShare = side > .5 ? vec2(1. - g.x, g.x - g.y) : vec2(1. - g.y, g.y - g.x);
  vSideA = dOn(cell, q, d);
  vSideB = dOn(cell + vec2(side, 1. - side), q, d);
  vSideC = dOn(cell + 1., q, d);
}
{
  vec3 a = instanceMatrix[0].xyz, b = instanceMatrix[1].xyz, along = mat3(dM) * d * uTree.w * dRise;
  float wide = length(a);
  vTurn = vec3(a.x, -a.z, wide * wide / length(b)) / wide;
  vTree = vec4(instanceMatrix[3].xyz, ${shadow ? "projectionMatrix[2][2] * length(along)" : "length(along)"});
  vCast = vec3(0.);
${shadow ? "" : "#if defined(USE_SHADOWMAP) && NUM_DIR_LIGHT_SHADOWS > 0\nvCast = (directionalShadowMatrix[0] * vec4(along, 0.)).xyz;\n#endif"}
}`,
      );
  };
  /** Sums the three views. Leaves the cover in `dPaint.a`, and the way the surface faces and how far forward it is. */
  const look = `${SHARED}
${varyings}
uniform sampler2D uColour; uniform sampler2D uForm;
vec4 dPaint; vec3 dWay; float dDeep;
void dLook(vec2 cell, vec4 side, float share) {
  vec2 at = side.xy, dx = dFdx(at) / FRAMES, dy = dFdy(at) / FRAMES;
  if (share < .004) return;
  vec4 m = textureGrad(uForm, (cell + clamp(at, .004, .996)) / FRAMES, dx, dy);
  if (m.a > .05) at += side.zw * (m.b / m.a * 2. - 1.);
  at = (cell + clamp(at, .004, .996)) / FRAMES;
  dPaint += textureGrad(uColour, at, dx, dy) * share;
  m = textureGrad(uForm, at, dx, dy);
  if (m.a < .01) return;
  vec3 n = m.xyz / m.a * 2. - 1., f = dSide(cell), r = dAcross(f);
  float w = share * m.a;
  dWay += (r * n.x + cross(f, r) * n.y + f * sqrt(max(0., 1. - dot(n.xy, n.xy)))) * w;
  dDeep += n.z * w;
}
void dSee() {
  dPaint = vec4(0.); dWay = vec3(0., 1e-4, 0.); dDeep = 0.;
  /* Mostly the nearest view: an even mix of three would blur the leaves. */
  vec3 share = vec3(vShare, 1. - vShare.x - vShare.y);
  share = max(share - max(share.x, max(share.y, share.z)) * .6, 0.);
  share /= share.x + share.y + share.z;
  dLook(vCell.xy, vSideA, share.x);
  dLook(vCell.xy + vec2(vCell.z, 1. - vCell.z), vSideB, share.y);
  dLook(vCell.xy + 1., vSideC, share.z);
  dDeep /= max(dPaint.a, .01);
}`;

  // One sample of each pixel or another is covered; what is there covers all that is behind it.
  const lit = new THREE.MeshStandardMaterial({
    roughness: s.conifer ? 0.75 : 0.62, envMapIntensity: 0.9, shadowSide: THREE.FrontSide, alphaToCoverage: true, blending: THREE.CustomBlending,
    blendSrc: THREE.OneFactor, blendDst: THREE.ZeroFactor, blendSrcAlpha: THREE.OneFactor, blendDstAlpha: THREE.OneFactor,
  });
  const through = new THREE.Color(s.through);
  lit.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    vertex(shader, false);
    leafLight(shader, through);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\nuniform mat4 projectionMatrix;\n${look}\n${shadeNeeds}`)
      .replace(
        "#include <map_fragment>",
        `dSee();
if (dPaint.a < .03) discard;
diffuseColor.rgb *= dPaint.rgb / dPaint.a;
{
  vec3 at = (isOrthographic ? vec3(0., 0., 1.) : normalize(vViewPosition)) * vTree.w * dDeep - vViewPosition;
  vec2 z = (projectionMatrix * vec4(at, 1.)).zw;
  gl_FragDepth = z.x / z.y * .5 + .5;
}`,
      )
      .replace(
        "#include <alphatest_fragment>",
        `${shade}
float dCover = smoothstep(.12, .62, dPaint.a);
#ifdef ALPHA_TO_COVERAGE
diffuseColor.a = dCover;
#else
if (dCover < .06 + .88 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715))))) discard;
#endif`,
      )
      .replace("#include <roughnessmap_fragment>", `#include <roughnessmap_fragment>\n${o.finish ?? ""}`)
      .replace(
        "#include <normal_fragment_maps>",
        `{
  vec3 n = normalize(dWay);
  normal = normalize((viewMatrix * vec4(vTurn.x * n.x + vTurn.y * n.z, n.y * vTurn.z, vTurn.x * n.z - vTurn.y * n.x, 0.)).xyz);
}`,
      )
      .replace("vDirectionalShadowCoord[ i ]", "( vDirectionalShadowCoord[ i ] + vec4( vCast * dDeep, 0.0 ) )");
  };
  lit.customProgramCacheKey = () => `distant-lit-${o.key}`;

  const depth = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  depth.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    vertex(shader, true);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", `#include <common>\n${look}`)
      // Two views can differ by a few decimetres in how far forward they put a twig. Shadows start that far behind it.
      .replace("#include <map_fragment>", "dSee();\nif (dPaint.a < .4) discard;\ndDeep -= .015;")
      .replace("0.5 * vHighPrecisionZW[ 0 ] / vHighPrecisionZW[ 1 ] + 0.5;", "0.5 * ( vHighPrecisionZW[ 0 ] + vTree.w * dDeep ) / vHighPrecisionZW[ 1 ] + 0.5;\ngl_FragDepth = fragCoordZ;");
  };
  depth.customProgramCacheKey = () => `distant-depth-${o.key}`;

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
  geometry.setAttribute("normal", new THREE.Float32BufferAttribute([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0], 3));
  geometry.setIndex([0, 1, 2, 0, 2, 3]);
  return { geometry, lit, depth };
}

/* ---------- For src/studio.ts ---------- */

/** One species three ways, left to right: grown in full, grown for the middle distance, and from its photographs. `px=64` sets their size. */
export function exhibit(option: string, renderer: THREE.WebGLRenderer) {
  const words = option.split(/\s+/);
  const species = (Object.keys(SPECIES) as Species[]).find((s) => words.includes(s)) ?? "sugarmaple";
  const s = SPECIES[species];
  const object = new THREE.Group();
  const gap = s.crown * 2.4;
  (["mid", "far"] as const).forEach((lod, i) => {
    const one = makeTree(species, { ...DISTANT, lod, smooth: true });
    one.group.position.x = (i - 1) * gap;
    object.add(one.group);
  });
  const { geometry, lit, depth } = distant(renderer, species, { px: Number(/px=(\d+)/.exec(option)?.[1] ?? 128), key: "studio" });
  const one = new THREE.InstancedMesh(geometry, lit, 1);
  one.setMatrixAt(0, new THREE.Matrix4().makeTranslation(gap, 0, 0));
  one.customDepthMaterial = depth;
  one.castShadow = one.receiveShadow = true;
  one.frustumCulled = false;
  object.add(one);
  return { object, reach: gap * 1.6 + s.height * 0.3 };
}
