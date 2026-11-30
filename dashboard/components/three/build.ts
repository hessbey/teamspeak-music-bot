// Building the scenery: simple volumes (cubes, roofs, cones, faceted balls) coloured face by face
// with three tones of the same material, depending on the face's orientation towards the sun.
// No lighting computed at render time: each face is a flat palette colour, like a pixel-art
// drawing, but the volumes stay in real 3D (perspective, parallax).
//
// The volumes of one group are merged into a single geometry (a single draw call).

import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

import type { Ramp } from './palette';

/** Light direction (sun or moon at the top right, slightly in front). */
export const LIGHT = new THREE.Vector3(0.55, 0.72, 0.42).normalize();

/** Thresholds of the three tones: lit face, neutral face, shaded face. */
const BRIGHT = 0.62;
const MID = 0.18;

const tmpA = new THREE.Vector3();
const tmpB = new THREE.Vector3();
const tmpC = new THREE.Vector3();
const colorCache = new Map<string, THREE.Color>();

/** three.js colour (linear space) of a CSS palette colour, cached. */
export function linear(hex: string): THREE.Color {
  let c = colorCache.get(hex);
  if (!c) {
    c = new THREE.Color(hex);
    colorCache.set(hex, c);
  }
  return c;
}

/**
 * Colours a geometry face by face (vertex colours): each triangle takes the light, neutral or
 * shadow tone of the ramp depending on its orientation. Keeps only position and colour (so it can
 * be merged).
 */
export function paint(source: THREE.BufferGeometry, ramp: Ramp | string): THREE.BufferGeometry {
  const geo = source.index ? source.toNonIndexed() : source;
  if (geo !== source) source.dispose();
  for (const name of Object.keys(geo.attributes)) if (name !== 'position') geo.deleteAttribute(name);
  geo.clearGroups();
  const pos = geo.attributes.position as THREE.BufferAttribute;
  const colors = new Float32Array(pos.count * 3);
  const tones = typeof ramp === 'string' ? [ramp, ramp, ramp] : ramp;
  for (let i = 0; i + 2 < pos.count; i += 3) {
    tmpA.fromBufferAttribute(pos, i);
    tmpB.fromBufferAttribute(pos, i + 1).sub(tmpA);
    tmpC.fromBufferAttribute(pos, i + 2).sub(tmpA);
    const n = tmpB.cross(tmpC).normalize();
    const d = n.dot(LIGHT);
    const c = linear(tones[d > BRIGHT ? 0 : d > MID ? 1 : 2]);
    for (let k = 0; k < 3; k++) {
      colors[(i + k) * 3] = c.r;
      colors[(i + k) * 3 + 1] = c.g;
      colors[(i + k) * 3 + 2] = c.b;
    }
  }
  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geo;
}

/** Gable roof prism: ridge along x, width w (x), height h, depth d (z). */
export function roofGeometry(w: number, h: number, d: number): THREE.BufferGeometry {
  const x = w / 2;
  const z = d / 2;
  // Front gable, back gable, front slope, back slope (counter-clockwise triangles).
  const v = [
    // right gable (+x)
    x, 0, z, x, 0, -z, x, h, 0,
    // left gable (-x)
    -x, 0, -z, -x, 0, z, -x, h, 0,
    // front slope (+z)
    -x, 0, z, x, 0, z, x, h, 0,
    -x, 0, z, x, h, 0, -x, h, 0,
    // back slope (-z)
    x, 0, -z, -x, 0, -z, -x, h, 0,
    x, 0, -z, -x, h, 0, x, h, 0,
  ];
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(v, 3));
  return geo;
}

export interface Place {
  x?: number;
  y?: number;
  z?: number;
  /** Rotation around the vertical axis (radians). */
  ry?: number;
  rz?: number;
  rx?: number;
  sx?: number;
  sy?: number;
  sz?: number;
}

const mtx = new THREE.Matrix4();
const quat = new THREE.Quaternion();
const euler = new THREE.Euler();
const vPos = new THREE.Vector3();
const vScale = new THREE.Vector3();

/** Accumulates coloured volumes then merges them into a single geometry. */
export class Builder {
  private parts: THREE.BufferGeometry[] = [];

  /** Adds a geometry (consumed), positioned then coloured. */
  add(geo: THREE.BufferGeometry, ramp: Ramp | string, p: Place = {}): this {
    euler.set(p.rx ?? 0, p.ry ?? 0, p.rz ?? 0);
    quat.setFromEuler(euler);
    vPos.set(p.x ?? 0, p.y ?? 0, p.z ?? 0);
    vScale.set(p.sx ?? 1, p.sy ?? 1, p.sz ?? 1);
    mtx.compose(vPos, quat, vScale);
    geo.applyMatrix4(mtx);
    this.parts.push(paint(geo, ramp));
    return this;
  }

  /** w × h × d box standing on y (base on the ground). */
  box(w: number, h: number, d: number, ramp: Ramp | string, p: Place = {}): this {
    const g = new THREE.BoxGeometry(w, h, d);
    g.translate(0, h / 2, 0);
    return this.add(g, ramp, p);
  }

  /** Gable roof standing on y. */
  roof(w: number, h: number, d: number, ramp: Ramp | string, p: Place = {}): this {
    return this.add(roofGeometry(w, h, d), ramp, p);
  }

  /** Faceted cone (fir tree, tower roof) standing on y. */
  cone(r: number, h: number, seg: number, ramp: Ramp | string, p: Place = {}): this {
    const g = new THREE.ConeGeometry(r, h, seg, 1, false, Math.PI / seg);
    g.translate(0, h / 2, 0);
    return this.add(g, ramp, p);
  }

  /** Faceted cylinder (tower, windmill) standing on y. */
  cylinder(rTop: number, rBottom: number, h: number, seg: number, ramp: Ramp | string, p: Place = {}): this {
    const g = new THREE.CylinderGeometry(rTop, rBottom, h, seg, 1, false, Math.PI / seg);
    g.translate(0, h / 2, 0);
    return this.add(g, ramp, p);
  }

  /** Faceted ball (foliage, cloud, hill): coarse icosahedron. */
  blob(r: number, ramp: Ramp | string, p: Place = {}, detail = 0): this {
    return this.add(new THREE.IcosahedronGeometry(r, detail), ramp, p);
  }

  /** Flat shape facing the camera (window, door): vertical w × h rectangle, bottom at y. */
  panel(w: number, h: number, color: string, p: Place = {}): this {
    const g = new THREE.PlaneGeometry(w, h);
    g.translate(0, h / 2, 0);
    return this.add(g, color, p);
  }

  get empty(): boolean {
    return this.parts.length === 0;
  }

  /** Merged geometry (intermediate pieces are released). */
  build(): THREE.BufferGeometry {
    const merged = this.parts.length ? mergeGeometries(this.parts, false) : new THREE.BufferGeometry();
    for (const g of this.parts) g.dispose();
    this.parts = [];
    merged.computeBoundingSphere();
    return merged;
  }
}

/**
 * Hill: faceted half-ellipsoid (base at y = 0), slightly bumpy so as not to look too regular.
 * seed makes the shape reproducible.
 */
export function hillGeometry(rx: number, ry: number, rz: number, seed: number, seg = 9): THREE.BufferGeometry {
  const g = new THREE.SphereGeometry(1, seg, 4, 0, Math.PI * 2, 0, Math.PI / 2);
  const pos = g.attributes.position as THREE.BufferAttribute;
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i);
    const y = pos.getY(i);
    const z = pos.getZ(i);
    const bump = y > 0.05 ? 1 + 0.08 * Math.sin(seed * 12.9898 + x * 5.1 + z * 3.7) : 1;
    pos.setXYZ(i, x * rx * bump, y * ry * bump, z * rz * bump);
  }
  return g;
}

/** Deterministic pseudo-random generator (mulberry32): the village is the same on every visit. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Pixel texture drawn from a text pattern: one letter per colour ("." = transparent).
 * Nearest filtering, no mipmaps: each texel stays a crisp square.
 */
export function patternTexture(rows: readonly string[], colors: Record<string, string>): THREE.DataTexture {
  const h = rows.length;
  const w = Math.max(...rows.map((r) => r.length));
  const data = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const ch = rows[y][x] ?? '.';
      const hex = colors[ch];
      if (!hex) continue;
      // sRGB bytes as is (texture declared as sRGB); DataTexture: first row at the bottom.
      const o = ((h - 1 - y) * w + x) * 4;
      data[o] = parseInt(hex.slice(1, 3), 16);
      data[o + 1] = parseInt(hex.slice(3, 5), 16);
      data[o + 2] = parseInt(hex.slice(5, 7), 16);
      data[o + 3] = 255;
    }
  }
  const tex = new THREE.DataTexture(data, w, h, THREE.RGBAFormat);
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}
