/**
 * 3D headsets rendered with three.js.
 *
 * Each headset is drawn with a GLB model from `public/models` when one is
 * available (`<model-slug>.glb`, then `<family>.glb`), otherwise with a
 * generic shape built from primitives (stem buds, stemless buds, headphones,
 * game controller).
 */
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { MeshoptDecoder } from "three/examples/jsm/libs/meshopt_decoder.module.js";
import type { ShapeFamily } from "./types";

/** Folder (under `public/`) where optional GLB models live. */
const MODELS_URL = "/models/";
/** Node names that drive the open animation, in procedural and GLB models. */
export const PART_LID = "lid";
export const PART_BUD_LEFT = "bud_left";
export const PART_BUD_RIGHT = "bud_right";
/** Default lid rotation (radians, around its local X axis) when fully open. */
const DEFAULT_LID_ANGLE = -1.85;
/** Default bud lift when fully open, as a fraction of the model height. */
const DEFAULT_BUD_LIFT = 0.22;

interface Palette {
  shell: THREE.MeshPhysicalMaterial;
  inner: THREE.MeshStandardMaterial;
  dark: THREE.MeshStandardMaterial;
  metal: THREE.MeshStandardMaterial;
  led: THREE.MeshStandardMaterial;
}

export interface HeadsetModel {
  root: THREE.Object3D;
  /** 0 = closed / buds stowed, 1 = lid open and buds lifted. */
  setOpen(progress: number): void;
  dispose(): void;
}

function createPalette(color: string): Palette {
  const base = new THREE.Color(color);
  return {
    shell: new THREE.MeshPhysicalMaterial({
      name: "shell",
      color: base,
      roughness: 0.32,
      metalness: 0,
      clearcoat: 0.8,
      clearcoatRoughness: 0.22,
    }),
    inner: new THREE.MeshStandardMaterial({
      color: base.clone().multiplyScalar(0.72),
      roughness: 0.7,
    }),
    dark: new THREE.MeshStandardMaterial({ color: 0x1c1c21, roughness: 0.55 }),
    metal: new THREE.MeshStandardMaterial({ color: 0xa3a3ab, metalness: 0.85, roughness: 0.3 }),
    led: new THREE.MeshStandardMaterial({
      color: 0x38d16a,
      emissive: 0x38d16a,
      emissiveIntensity: 1.4,
    }),
  };
}

function mesh(geometry: THREE.BufferGeometry, material: THREE.Material) {
  const m = new THREE.Mesh(geometry, material);
  m.castShadow = false;
  m.receiveShadow = false;
  return m;
}

/** Bud with a round head and a long stem. `side` mirrors it for the right ear. */
function stemBud(p: Palette, side: 1 | -1) {
  const bud = new THREE.Group();
  const head = mesh(new THREE.SphereGeometry(0.24, 48, 32), p.shell);
  head.scale.set(1, 0.92, 1.08);
  bud.add(head);

  const tip = mesh(new THREE.SphereGeometry(0.13, 32, 16), p.dark);
  tip.scale.set(0.45, 0.9, 0.9);
  tip.position.set(-0.2 * side, 0.02, 0.06);
  bud.add(tip);

  const grille = mesh(new THREE.CircleGeometry(0.05, 24), p.dark);
  grille.position.set(0, 0.02, 0.262);
  bud.add(grille);

  const stem = mesh(new THREE.CapsuleGeometry(0.07, 0.6, 8, 24), p.shell);
  stem.position.set(0.02 * side, -0.44, 0);
  bud.add(stem);

  const cap = mesh(new THREE.CylinderGeometry(0.071, 0.071, 0.03, 24), p.metal);
  cap.position.set(0.02 * side, -0.8, 0);
  bud.add(cap);
  return bud;
}

/** Stemless "bean" bud with a nozzle and ear tip. */
function beanBud(p: Palette, side: 1 | -1) {
  const bud = new THREE.Group();
  const body = mesh(new THREE.SphereGeometry(0.28, 48, 32), p.shell);
  body.scale.set(1.08, 0.8, 0.92);
  bud.add(body);

  const face = mesh(new THREE.CircleGeometry(0.17, 40), p.inner);
  face.position.set(0, 0, 0.262);
  bud.add(face);

  const nozzle = mesh(new THREE.CylinderGeometry(0.085, 0.1, 0.2, 32), p.dark);
  nozzle.rotation.z = (Math.PI / 2) * side;
  nozzle.rotation.y = 0.35 * side;
  nozzle.position.set(-0.3 * side, -0.02, -0.06);
  bud.add(nozzle);

  const tip = mesh(new THREE.SphereGeometry(0.11, 32, 16), p.dark);
  tip.scale.set(0.8, 1, 1);
  tip.position.set(-0.41 * side, -0.02, -0.1);
  bud.add(tip);
  return bud;
}

interface CaseSpec {
  width: number;
  baseHeight: number;
  lidHeight: number;
  depth: number;
  radius: number;
  budSpacing: number;
  budRest: number;
  budLift: number;
  makeBud: (p: Palette, side: 1 | -1) => THREE.Group;
  budTilt: number;
}

const CASES: Record<"stem" | "bean", CaseSpec> = {
  stem: {
    width: 1.5,
    baseHeight: 1.06,
    lidHeight: 0.42,
    depth: 0.68,
    radius: 0.3,
    budSpacing: 0.3,
    budRest: 0.28,
    budLift: 0.42,
    makeBud: stemBud,
    budTilt: 0,
  },
  bean: {
    width: 1.6,
    baseHeight: 0.62,
    lidHeight: 0.38,
    depth: 0.92,
    radius: 0.3,
    budSpacing: 0.4,
    budRest: 0.22,
    budLift: 0.36,
    makeBud: beanBud,
    budTilt: -0.5,
  },
};

function caseModel(p: Palette, spec: CaseSpec): HeadsetModel {
  const root = new THREE.Group();
  const top = spec.baseHeight / 2;

  const base = mesh(
    new RoundedBoxGeometry(spec.width, spec.baseHeight, spec.depth, 6, spec.radius),
    p.shell,
  );
  root.add(base);

  // Inner tray, kept within the flat part of the rounded top face.
  const flat = 2 * spec.radius + 0.04;
  const well = mesh(
    new RoundedBoxGeometry(spec.width - flat, 0.02, Math.max(spec.depth - flat, 0.1), 2, 0.01),
    p.inner,
  );
  well.position.y = top + 0.002;
  root.add(well);

  const led = mesh(new THREE.SphereGeometry(0.025, 16, 8), p.led);
  led.position.set(0, top - 0.22, spec.depth / 2 + 0.002);
  root.add(led);

  // Lid hinges on the back top edge.
  const hinge = new THREE.Group();
  hinge.name = PART_LID;
  hinge.position.set(0, top, -spec.depth / 2);
  const lid = mesh(
    new RoundedBoxGeometry(spec.width, spec.lidHeight, spec.depth, 6, Math.min(spec.radius, spec.lidHeight / 2 - 0.01)),
    p.shell,
  );
  lid.position.set(0, spec.lidHeight / 2, spec.depth / 2);
  hinge.add(lid);
  root.add(hinge);

  const buds = ([1, -1] as const).map((side) => {
    const bud = spec.makeBud(p, side);
    // Left bud sits on the viewer's right, as when looking into an open case.
    bud.position.set(-spec.budSpacing * side, spec.budRest, 0.02);
    bud.rotation.x = spec.budTilt;
    bud.name = side === 1 ? PART_BUD_LEFT : PART_BUD_RIGHT;
    root.add(bud);
    return bud;
  });

  return {
    root,
    setOpen(progress) {
      const t = THREE.MathUtils.clamp(progress, 0, 1);
      hinge.rotation.x = -1.85 * t;
      const lift = THREE.MathUtils.smoothstep(t, 0.35, 1) * spec.budLift;
      for (const bud of buds) bud.position.y = spec.budRest + lift;
      led.visible = t > 0.2;
    },
    dispose: () => disposeTree(root),
  };
}

function headphonesModel(p: Palette): HeadsetModel {
  const root = new THREE.Group();

  const band = mesh(new THREE.TorusGeometry(0.72, 0.06, 20, 80, Math.PI), p.metal);
  band.position.y = 0.22;
  root.add(band);

  const canopy = mesh(new THREE.TorusGeometry(0.66, 0.09, 20, 80, Math.PI * 0.8), p.inner);
  canopy.rotation.z = Math.PI * 0.1;
  canopy.position.y = 0.2;
  root.add(canopy);

  for (const side of [1, -1]) {
    const arm = mesh(new THREE.CylinderGeometry(0.03, 0.03, 0.34, 16), p.metal);
    arm.position.set(0.72 * side, 0.08, 0);
    root.add(arm);

    const cup = mesh(new RoundedBoxGeometry(0.34, 0.66, 0.56, 6, 0.16), p.shell);
    cup.position.set(0.74 * side, -0.32, 0);
    root.add(cup);

    const cushion = mesh(new RoundedBoxGeometry(0.12, 0.6, 0.5, 4, 0.06), p.dark);
    cushion.position.set(0.54 * side, -0.32, 0);
    root.add(cushion);
  }

  return { root, setOpen: () => {}, dispose: () => disposeTree(root) };
}

/** Outline of a controller body, clockwise from the top centre. */
function gamepadShape() {
  const shape = new THREE.Shape();
  shape.moveTo(0, 0.46);
  shape.lineTo(0.42, 0.46);
  shape.bezierCurveTo(0.68, 0.54, 0.86, 0.42, 0.95, 0.14);
  shape.bezierCurveTo(1.06, -0.2, 1.12, -0.52, 1.0, -0.68);
  shape.bezierCurveTo(0.88, -0.82, 0.72, -0.72, 0.6, -0.5);
  shape.bezierCurveTo(0.52, -0.34, 0.42, -0.28, 0.28, -0.28);
  shape.lineTo(-0.28, -0.28);
  shape.bezierCurveTo(-0.42, -0.28, -0.52, -0.34, -0.6, -0.5);
  shape.bezierCurveTo(-0.72, -0.72, -0.88, -0.82, -1.0, -0.68);
  shape.bezierCurveTo(-1.12, -0.52, -1.06, -0.2, -0.95, 0.14);
  shape.bezierCurveTo(-0.86, 0.42, -0.68, 0.54, -0.42, 0.46);
  shape.closePath();
  return shape;
}

/** Controller, front facing +Z: offset sticks, or both at the bottom. */
function gamepadModel(p: Palette, layout: "offset" | "symmetric"): HeadsetModel {
  const symmetric = layout === "symmetric";
  const root = new THREE.Group();
  const add = (geometry: THREE.BufferGeometry, material: THREE.Material, x: number, y: number, z: number) => {
    const part = mesh(geometry, material);
    part.position.set(x, y, z);
    root.add(part);
    return part;
  };
  /** Disc lying on the front face. */
  const disc = (radius: number, depth: number, material: THREE.Material, x: number, y: number, z: number) => {
    const part = add(new THREE.CylinderGeometry(radius, radius, depth, 40), material, x, y, z);
    part.rotation.x = Math.PI / 2;
    return part;
  };

  const depth = 0.16;
  const bevel = 0.11;
  const body = new THREE.ExtrudeGeometry(symmetric ? playstationShape() : gamepadShape(), {
    depth,
    bevelEnabled: true,
    bevelThickness: bevel,
    bevelSize: 0.07,
    bevelOffset: -0.07,
    bevelSegments: 10,
    curveSegments: 32,
  });
  add(body, p.shell, 0, 0, -depth / 2);
  const front = depth / 2 + bevel;

  const sticks = symmetric
    ? [
        [-0.32, -0.12],
        [0.32, -0.12],
      ]
    : [
        [-0.6, 0.17],
        [0.3, -0.08],
      ];
  for (const [x, y] of sticks) {
    disc(0.17, 0.03, p.inner, x, y, front);
    disc(0.06, 0.14, p.dark, x, y, front + 0.06);
    disc(0.12, 0.05, p.dark, x, y, front + 0.14);
    const rim = add(new THREE.TorusGeometry(0.11, 0.022, 12, 40), p.dark, x, y, front + 0.165);
    rim.scale.z = 0.8;
  }

  const [padX, padY] = symmetric ? [-0.64, 0.17] : [-0.3, -0.08];
  add(new RoundedBoxGeometry(0.27, 0.09, 0.07, 4, 0.02), p.dark, padX, padY, front + 0.01);
  add(new RoundedBoxGeometry(0.09, 0.27, 0.07, 4, 0.02), p.dark, padX, padY, front + 0.01);

  for (const [x, y] of [
    [0, 0.12],
    [0, -0.12],
    [0.12, 0],
    [-0.12, 0],
  ]) {
    disc(0.052, 0.07, p.dark, (symmetric ? 0.64 : 0.6) + x, 0.17 + y, front + 0.01);
  }

  if (symmetric) {
    // Touch pad with a light strip on each side.
    add(new RoundedBoxGeometry(0.62, 0.34, 0.04, 4, 0.02), p.inner, 0, 0.24, front);
    for (const side of [1, -1]) {
      add(new RoundedBoxGeometry(0.018, 0.3, 0.03, 3, 0.008), p.led, 0.335 * side, 0.24, front);
    }
    disc(0.04, 0.03, p.dark, 0, -0.12, front);
  } else {
    disc(0.065, 0.03, p.metal, 0, 0.27, front);
    disc(0.028, 0.03, p.dark, -0.15, 0.17, front);
    disc(0.028, 0.03, p.dark, 0.15, 0.17, front);
  }

  for (const side of [1, -1]) {
    const bumper = add(new RoundedBoxGeometry(0.42, 0.1, 0.16, 5, 0.045), p.dark, 0.6 * side, 0.45, 0.02);
    bumper.rotation.z = -0.12 * side;
    const trigger = add(new RoundedBoxGeometry(0.28, 0.17, 0.22, 5, 0.07), p.dark, 0.62 * side, 0.43, -0.17);
    trigger.rotation.z = -0.12 * side;
  }

  return { root, setOpen: () => {}, dispose: () => disposeTree(root) };
}

/** Outline of a PlayStation style controller: wide top, long slim grips. */
function playstationShape() {
  const shape = new THREE.Shape();
  shape.moveTo(0, 0.44);
  shape.lineTo(0.4, 0.44);
  shape.bezierCurveTo(0.6, 0.5, 0.82, 0.48, 0.92, 0.26);
  shape.bezierCurveTo(1.04, -0.02, 1.12, -0.5, 1.02, -0.72);
  shape.bezierCurveTo(0.92, -0.88, 0.76, -0.78, 0.68, -0.58);
  shape.bezierCurveTo(0.62, -0.42, 0.56, -0.34, 0.42, -0.34);
  shape.lineTo(-0.42, -0.34);
  shape.bezierCurveTo(-0.56, -0.34, -0.62, -0.42, -0.68, -0.58);
  shape.bezierCurveTo(-0.76, -0.78, -0.92, -0.88, -1.02, -0.72);
  shape.bezierCurveTo(-1.12, -0.5, -1.04, -0.02, -0.92, 0.26);
  shape.bezierCurveTo(-0.82, 0.48, -0.6, 0.5, -0.4, 0.44);
  shape.closePath();
  return shape;
}

/** Centres the model and scales it to a common size, measured fully open. */
function normalize(model: HeadsetModel): HeadsetModel {
  model.setOpen(1);
  const box = new THREE.Box3().setFromObject(model.root);
  const size = box.getSize(new THREE.Vector3());
  const center = box.getCenter(new THREE.Vector3());
  const pivot = new THREE.Group();
  model.root.position.sub(center);
  pivot.add(model.root);
  pivot.scale.setScalar(2.0 / Math.max(size.x, size.y, size.z, 1e-6));
  model.setOpen(0);
  return { root: pivot, setOpen: model.setOpen, dispose: model.dispose };
}

/** Generic procedural model for a family. */
export function buildHeadset(family: ShapeFamily, color: string): HeadsetModel {
  const palette = createPalette(color);
  switch (family) {
    case "headphones":
      return normalize(headphonesModel(palette));
    case "gamepad":
      return normalize(gamepadModel(palette, "offset"));
    case "playstation":
      return normalize(gamepadModel(palette, "symmetric"));
    default:
      return normalize(caseModel(palette, CASES[family]));
  }
}

/** File name used to look up a model specific GLB, e.g. "airpods-pro-2". */
export function modelSlug(model: string): string {
  return model
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);
/** Loaded scenes by file name; `null` when the file is missing or invalid. */
const gltfScenes = new Map<string, Promise<THREE.Group | null>>();

function loadGltf(name: string): Promise<THREE.Group | null> {
  let scene = gltfScenes.get(name);
  if (!scene) {
    scene = loader.loadAsync(`${MODELS_URL}${name}.glb`).then(
      (gltf) => gltf.scene,
      () => null,
    );
    gltfScenes.set(name, scene);
  }
  return scene;
}

/**
 * Wraps a GLB scene as a headset model.
 *
 * - Materials named like `shell`, `body` or `case` take the user's model colour.
 * - A node named `lid` rotates around its own X axis to open. Its pivot must sit
 *   on the hinge. The angle can be overridden with the glTF extra `openAngle`.
 * - Nodes named `bud_left` / `bud_right` rise along their parent's Y axis. The
 *   distance can be overridden with the glTF extra `lift` (model units).
 */
export function headsetFromGltf(source: THREE.Object3D, color: string): HeadsetModel {
  // Geometry and textures stay shared with the cached scene; only tinted
  // materials are cloned.
  const root = source.clone(true);
  const owned: THREE.Material[] = [];
  const tint = new THREE.Color(color);
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    const replace = (m: THREE.Material) => {
      if (!/shell|body|case/i.test(m.name) || !("color" in m)) return m;
      const copy = m.clone() as THREE.Material & { color: THREE.Color };
      copy.color.copy(tint);
      owned.push(copy);
      return copy;
    };
    obj.material = Array.isArray(obj.material) ? obj.material.map(replace) : replace(obj.material);
  });

  const height = new THREE.Box3().setFromObject(root).getSize(new THREE.Vector3()).y;
  const lid = root.getObjectByName(PART_LID);
  const lidRest = lid?.rotation.x ?? 0;
  const lidAngle = Number(lid?.userData.openAngle ?? DEFAULT_LID_ANGLE);
  const buds = [PART_BUD_LEFT, PART_BUD_RIGHT]
    .map((name) => root.getObjectByName(name))
    .filter((bud): bud is THREE.Object3D => !!bud)
    .map((bud) => {
      // Lift is given in model units; convert to the bud parent's space.
      const parentScale = bud.parent ? bud.parent.getWorldScale(new THREE.Vector3()).y : 1;
      const lift = Number(bud.userData.lift ?? height * DEFAULT_BUD_LIFT) / (parentScale || 1);
      return { bud, rest: bud.position.y, lift };
    });

  return normalize({
    root,
    setOpen(progress) {
      const t = THREE.MathUtils.clamp(progress, 0, 1);
      if (lid) lid.rotation.x = lidRest + lidAngle * t;
      const rise = THREE.MathUtils.smoothstep(t, 0.35, 1);
      for (const { bud, rest, lift } of buds) bud.position.y = rest + lift * rise;
    },
    dispose() {
      // Shared resources keep every renderer that drew them alive until they
      // are disposed. The cached scene stays usable: they are uploaded again
      // the next time they are drawn.
      releaseShared(source);
      owned.forEach((m) => m.dispose());
    },
  });
}

/** First words that name a product rather than a brand. */
const PRODUCT_LINES = new Set(["dualsense"]);

/**
 * GLB names to try for a model, most specific first: the slug, then the slug
 * with trailing words dropped ("airpods-pro-2-usb-c" … "airpods-pro"), so one
 * file can serve a whole line of models. The bare first word is skipped, since
 * a brand name alone says nothing about the shape, unless it is the whole name
 * or a product line.
 */
export function modelFileNames(model: string): string[] {
  const words = modelSlug(model).split("-").filter(Boolean);
  const names: string[] = [];
  const shortest = words.length === 1 || PRODUCT_LINES.has(words[0]) ? 1 : 2;
  for (let n = words.length; n >= shortest; n--) names.push(words.slice(0, n).join("-"));
  return names;
}

/**
 * Best available model: a model specific GLB (see `modelFileNames`), then
 * `<family>.glb`, then the procedural shape.
 */
export async function loadHeadset(
  family: ShapeFamily,
  color: string,
  model?: string,
): Promise<HeadsetModel> {
  const names = [...(model ? modelFileNames(model) : []), family];
  for (const name of names) {
    const scene = await loadGltf(name);
    if (scene) return headsetFromGltf(scene, color);
  }
  return buildHeadset(family, color);
}

/** Frees what renderers hold for a cached scene, without emptying the scene. */
function releaseShared(root: THREE.Object3D) {
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    obj.geometry.dispose();
    const materials: THREE.Material[] = Array.isArray(obj.material) ? obj.material : [obj.material];
    for (const material of materials) {
      for (const value of Object.values(material)) {
        if (value instanceof THREE.Texture) value.dispose();
      }
      material.dispose();
    }
  });
}

function disposeTree(root: THREE.Object3D) {
  const materials = new Set<THREE.Material>();
  root.traverse((obj) => {
    if (obj instanceof THREE.Mesh) {
      obj.geometry.dispose();
      materials.add(obj.material as THREE.Material);
    }
  });
  materials.forEach((m) => m.dispose());
}

function createStage(renderer: THREE.WebGLRenderer) {
  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  const environment = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  pmrem.dispose();
  scene.environment = environment;

  const key = new THREE.DirectionalLight(0xffffff, 1.6);
  key.position.set(2, 3, 4);
  scene.add(key);
  const rim = new THREE.DirectionalLight(0xffffff, 0.7);
  rim.position.set(-3, 1, -2);
  scene.add(rim);

  const camera = new THREE.PerspectiveCamera(CAMERA_FOV, 1, 0.1, 50);
  camera.position.set(0, 0.7, 4.8);
  camera.lookAt(0, -0.04, 0);
  return { scene, camera, environment };
}

const CAMERA_FOV = 30;
const TAN_HALF_FOV = Math.tan(THREE.MathUtils.degToRad(CAMERA_FOV) / 2);
/** Height of the camera over the model, per unit of distance. */
const CAMERA_RISE = 0.12;
/** Forward tilt of the turning model, radians. */
const MODEL_TILT = 0.12;

/** Space the model takes while fully open and turning around its Y axis. */
interface Extent {
  /** Largest distance of any vertex from the Y axis. */
  radial: number;
  halfHeight: number;
  centerY: number;
  /** Closest the camera can be before a low point at the front, such as the
   * grip of a controller, leaves the view. */
  minDistance: number;
}

function modelExtent(model: HeadsetModel): Extent {
  model.setOpen(1);
  model.root.updateWorldMatrix(true, true);
  let radial = 0;
  let minY = Infinity;
  let maxY = -Infinity;
  let low = -Infinity;
  const v = new THREE.Vector3();
  model.root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh)) return;
    const pos = obj.geometry.getAttribute("position");
    // Every few vertices is plenty for framing and keeps this fast.
    const step = Math.max(1, Math.floor(pos.count / 4000));
    for (let i = 0; i < pos.count; i += step) {
      v.fromBufferAttribute(pos, i).applyMatrix4(obj.matrixWorld);
      const r = Math.hypot(v.x, v.z);
      radial = Math.max(radial, r);
      // Seen from above and tilted, what comes closer also looks lower.
      low = Math.max(low, -v.y + r * (CAMERA_RISE + MODEL_TILT + TAN_HALF_FOV));
      minY = Math.min(minY, v.y);
      maxY = Math.max(maxY, v.y);
    }
  });
  model.setOpen(0);
  const centerY = (minY + maxY) / 2;
  return {
    radial,
    halfHeight: (maxY - minY) / 2,
    centerY,
    minDistance: (low + centerY) / TAN_HALF_FOV,
  };
}

/** Moves the camera so the turning model fills the view at this aspect. */
function fitCamera(camera: THREE.PerspectiveCamera, extent: Extent, aspect: number, margin = 1.08) {
  camera.aspect = aspect;
  const tanH = TAN_HALF_FOV * aspect;
  // Distance to the turning axis; the nearest point of the model is `radial`
  // closer, so frame from there.
  const distance = Math.max(
    extent.radial + margin * Math.max(extent.halfHeight / TAN_HALF_FOV, extent.radial / tanH),
    extent.minDistance,
  );
  camera.position.set(0, extent.centerY + distance * CAMERA_RISE, distance);
  camera.lookAt(0, extent.centerY, 0);
  camera.updateProjectionMatrix();
}

function createRenderer(canvas: HTMLCanvasElement, preserveDrawingBuffer = false) {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: true,
    preserveDrawingBuffer,
    powerPreference: "low-power",
  });
  renderer.setClearColor(0x000000, 0);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  return renderer;
}

const easeOutCubic = (t: number) => 1 - Math.pow(1 - THREE.MathUtils.clamp(t, 0, 1), 3);

/** Live, animated scene: lid opens, buds rise and the model turns slowly. */
export class HeadsetScene {
  private renderer: THREE.WebGLRenderer;
  private scene: THREE.Scene;
  private camera: THREE.PerspectiveCamera;
  private environment: THREE.Texture;
  private model: HeadsetModel;
  private frame = 0;
  private startedAt = 0;
  private resizeObserver: ResizeObserver;
  private extent: Extent;

  static async create(
    canvas: HTMLCanvasElement,
    family: ShapeFamily,
    color: string,
    model?: string,
  ): Promise<HeadsetScene> {
    return new HeadsetScene(canvas, await loadHeadset(family, color, model));
  }

  private constructor(
    private canvas: HTMLCanvasElement,
    model: HeadsetModel,
  ) {
    this.renderer = createRenderer(canvas);
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    const stage = createStage(this.renderer);
    this.scene = stage.scene;
    this.camera = stage.camera;
    this.environment = stage.environment;
    this.model = model;
    this.extent = modelExtent(model);
    this.model.root.rotation.x = MODEL_TILT;
    this.scene.add(this.model.root);
    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(canvas);
    this.resize();
  }

  start() {
    this.startedAt = performance.now();
    const loop = (now: number) => {
      const t = (now - this.startedAt) / 1000;
      this.model.setOpen(easeOutCubic((t - 0.25) / 0.9));
      // Settle in from a three-quarter view, then keep turning slowly.
      this.model.root.rotation.y = -0.6 + t * 0.75;
      this.renderer.render(this.scene, this.camera);
      this.frame = requestAnimationFrame(loop);
    };
    this.frame = requestAnimationFrame(loop);
  }

  stop() {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
  }

  /** The canvas cannot be used again: its WebGL context is given up. */
  dispose() {
    this.stop();
    this.resizeObserver.disconnect();
    this.model.dispose();
    this.environment.dispose();
    this.renderer.dispose();
    // Otherwise the GPU memory waits for the garbage collector.
    this.renderer.forceContextLoss();
  }

  private resize() {
    const { clientWidth: w, clientHeight: h } = this.canvas;
    if (w === 0 || h === 0) return;
    this.renderer.setSize(w, h, false);
    fitCamera(this.camera, this.extent, w / h);
  }
}

const snapshots = new Map<string, Promise<string>>();

/** Still image of the open headset, cached per model, colour and size. */
export function renderSnapshot(
  family: ShapeFamily,
  color: string,
  size = 160,
  model?: string,
): Promise<string> {
  const key = `${model ?? ""}|${family}|${color}|${size}`;
  let url = snapshots.get(key);
  if (!url) {
    url = loadHeadset(family, color, model).then((headset) => snapshot(headset, size));
    snapshots.set(key, url);
  }
  return url;
}

function snapshot(model: HeadsetModel, size: number): string {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const renderer = createRenderer(canvas, true);
  renderer.setSize(size, size, false);
  const { scene, camera, environment } = createStage(renderer);
  fitCamera(camera, modelExtent(model), 1);
  model.setOpen(1);
  model.root.rotation.set(MODEL_TILT, -0.55, 0);
  scene.add(model.root);
  renderer.render(scene, camera);
  const url = canvas.toDataURL("image/png");

  model.dispose();
  environment.dispose();
  renderer.dispose();
  renderer.forceContextLoss();
  return url;
}
