/**
 * Pixelated 3D rendering for @react-three/fiber: the scene is rendered at a very low resolution,
 * then scaled up without smoothing or antialiasing, and can be reduced to a limited palette with
 * ordered dithering (Bayer 4 × 4). Result: real big pixels, matching the "pixel village" art style.
 *
 * Usage (in a component loaded in the browser only, for example through next/dynamic ssr: false):
 *
 *   import { PixelCanvas, usePixelPalette } from '@/components/fx/pixel';
 *
 *   function Decor() {
 *     const palette = usePixelPalette(); // PALETTE_NUIT or PALETTE_JOUR depending on the theme
 *     return (
 *       <PixelCanvas pixelSize={4} palette={palette} camera={{ position: [0, 1, 4], fov: 40 }}>
 *         <ambientLight intensity={0.6} />
 *         <directionalLight position={[3, 4, 2]} intensity={1.6} />
 *         <mesh><boxGeometry /><meshStandardMaterial color="#b8402f" flatShading /></mesh>
 *       </PixelCanvas>
 *     );
 *   }
 *
 * - pixelSize: size of a rendered pixel, in CSS pixels (4 by default). The canvas is sized to an
 *   exact multiple of pixelSize (the remainder, less than one pixel, is cropped): all pixels are equal.
 * - palette: allowed colours (32 at most, CSS strings "#rrggbb" or numbers 0xrrggbb); null
 *   (default) to keep the original colours.
 * - dither: strength of the ordered dithering (Bayer 4 × 4) between the two closest palette colours
 *   (0: flat colours only, 1 by default: full checkerboard halfway). A colour already in the
 *   palette always stays flat; only gradients (shadows, highlights) are dithered.
 * - toneMapped: applies ACES tone mapping before the palette (brightly lit scenes).
 * - effects: other post-processing effects (@react-three/postprocessing), applied BEFORE the palette.
 *   Avoid blurring effects (Bloom, DepthOfField…): they defeat the pixel look.
 * - The other props are those of <Canvas> (camera, frameloop, onCreated, onPointerMissed…),
 *   except dpr, flat and linear, which are fixed here. gl only accepts parameters (an object),
 *   merged with ours: antialias stays disabled.
 * - For a crisp result: flatShading materials (or MeshToonMaterial), NearestFilter textures
 *   (see pixelTexture), few small details (an object should span several pixels).
 * - Transparent background by default (the CSS scenery behind stays visible); <color attach="background" …>
 *   for a solid background. With a palette, transparency becomes all or nothing.
 * - Without a palette, PixelCanvas adds no post-processing: only the unsmoothed upscaling creates
 *   the pixel effect (the cheapest option).
 * - onContextLost: called if the browser takes away the WebGL context (too many open contexts,
 *   driver reset…). The canvas is then removed; the caller shows its static image instead.
 * - Reduced animations: frameloop="demand" and useFixedRate(REDUCED_FPS) in the scene, for a
 *   fixed, low frame rate instead of the screen's.
 */

import { Canvas, useThree, type CanvasProps } from '@react-three/fiber';
import { EffectComposer, ToneMapping, createEffectComponent } from '@react-three/postprocessing';
import { BlendFunction, Effect, ToneMappingMode } from 'postprocessing';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { Color, NearestFilter, Uniform, Vector3, type Texture, type WebGLRendererParameters } from 'three';

/* ------------------------------------------------------------------ */
/* Palettes                                                            */
/* ------------------------------------------------------------------ */

/** Raw palette of the art style (same values as the --c-* variables in styles/globals.css). */
export const PIXEL_COLORS = {
  encre: '#140e0c',
  brou: '#2b1a10',
  nuit0: '#141127',
  nuit1: '#1a1626',
  nuit2: '#241e36',
  nuit3: '#2e2747',
  nuit4: '#3d3560',
  ardoise: '#5b5478',
  pierre0: '#4a4652',
  pierre1: '#6e6874',
  pierre2: '#9a93a0',
  pierre3: '#c9c2c4',
  bois0: '#241915',
  bois1: '#2b1e19',
  bois2: '#3b2a24',
  bois3: '#5a4032',
  bois4: '#7a5a45',
  bois5: '#7a4a2a',
  bois6: '#a8723f',
  ocre: '#d08c45',
  miel: '#f2b84b',
  paille: '#f7dc8a',
  parchemin0: '#e0c99a',
  parchemin1: '#e9cf9b',
  parchemin2: '#f4e6c4',
  parchemin3: '#fff4d6',
  creme: '#fffaf0',
  sable: '#cdb999',
  rouille: '#9b3d12',
  vin: '#6e1f22',
  rouge0: '#8a2a22',
  rouge1: '#b8402f',
  rouge2: '#e0634a',
  corail: '#ff8f7a',
  sapin: '#1f4a32',
  herbe0: '#2f6b25',
  herbe1: '#4f9a3a',
  herbe2: '#8fd36a',
  marine: '#1d2f5c',
  bleu: '#1d4fa8',
  azur: '#4a8fd0',
  ciel0: '#7fbfe6',
  ciel1: '#a6d8f2',
  ciel2: '#c9e8f6',
  soleil: '#ffe14d',
} as const;

export type PaletteInput = readonly (string | number)[];

const C = PIXEL_COLORS;

/** Night: ink sky, wood, stone, torchlight, a little green and red (24 colours). */
export const PALETTE_NUIT: PaletteInput = [
  C.encre, C.nuit0, C.nuit1, C.nuit2, C.nuit3, C.nuit4, C.ardoise,
  C.pierre0, C.pierre1, C.pierre2,
  C.bois1, C.bois2, C.bois3, C.bois4, C.bois6,
  C.ocre, C.miel, C.paille, C.parchemin2,
  C.vin, C.rouge1, C.rouge2,
  C.sapin, C.herbe0,
];

/** Day: blue sky, grass, light wood, parchment, red roofs (24 colours). */
export const PALETTE_JOUR: PaletteInput = [
  C.brou, C.bois2, C.bois5, C.bois6, C.ocre, C.miel, C.paille,
  C.parchemin0, C.parchemin2, C.creme,
  C.pierre1, C.pierre2, C.pierre3,
  C.rouge0, C.rouge1, C.rouge2,
  C.sapin, C.herbe0, C.herbe1, C.herbe2,
  C.marine, C.azur, C.ciel0, C.ciel1,
];

/** Palette of the current theme (prefers-color-scheme), followed live. Night on first render. */
export function usePixelPalette(): PaletteInput {
  const [light, setLight] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: light)');
    if (!mq) return;
    const on = () => setLight(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return light ? PALETTE_JOUR : PALETTE_NUIT;
}

/** Prepares a texture for pixel rendering: magnified and minified without smoothing, no mipmaps. */
export function pixelTexture<T extends Texture>(tex: T): T {
  tex.magFilter = NearestFilter;
  tex.minFilter = NearestFilter;
  tex.generateMipmaps = false;
  tex.needsUpdate = true;
  return tex;
}

/* ------------------------------------------------------------------ */
/* Palette + dithering effect                                          */
/* ------------------------------------------------------------------ */

const MAX_COLORS = 32;

// Colours arrive in linear space: compared with the palette in sRGB (the space it is defined in),
// then returned in linear space so that the output conversion gives back the exact palette colours.
const FRAGMENT = /* glsl */ `
uniform vec3 uPalette[${MAX_COLORS}];
uniform int uCount;
uniform float uDither;

float pxBayer2(vec2 a) {
  a = floor(a);
  return fract(dot(a, vec2(0.5, a.y * 0.75)));
}
float pxBayer4(vec2 a) {
  return pxBayer2(0.5 * a) * 0.25 + pxBayer2(a);
}
vec3 pxToSrgb(vec3 c) {
  return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
}
vec3 pxToLinear(vec3 c) {
  return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c));
}

void mainImage(const in vec4 inputColor, const in vec2 uv, out vec4 outputColor) {
  vec3 c = pxToSrgb(clamp(inputColor.rgb, 0.0, 1.0));
  // The two closest palette colours (distance weighted by the eye's sensitivity).
  vec3 w = vec3(0.299, 0.587, 0.114);
  vec3 c1 = uPalette[0];
  vec3 c2 = uPalette[0];
  float d1 = 1e9;
  float d2 = 1e9;
  for (int i = 0; i < ${MAX_COLORS}; i++) {
    if (i >= uCount) break;
    vec3 d = c - uPalette[i];
    float dist = dot(d * d, w);
    if (dist < d1) {
      d2 = d1; c2 = c1;
      d1 = dist; c1 = uPalette[i];
    } else if (dist < d2) {
      d2 = dist; c2 = uPalette[i];
    }
  }
  // Ordered dithering between those two colours: a palette colour stays a flat fill, a colour
  // halfway between them gives a checkerboard. t is 0 on c1 and 0.5 halfway to c2.
  vec3 seg = c2 - c1;
  float t = clamp(dot(c - c1, seg) / max(dot(seg, seg), 1e-6), 0.0, 0.5);
  // Centred thresholds (1/32 ... 31/32): a tiny rounding error never triggers a dot.
  vec3 best = pxBayer4(gl_FragCoord.xy) + 0.03125 < t * uDither ? c2 : c1;
  // All-or-nothing transparency (no half pixels); colour premultiplied like the rest of the render.
  float a = step(0.5, inputColor.a);
  outputColor = vec4(pxToLinear(best) * a, a);
}
`;

function toVectors(palette: PaletteInput): Vector3[] {
  const out: Vector3[] = [];
  const col = new Color();
  for (const p of palette.slice(0, MAX_COLORS)) {
    // Raw sRGB components (no conversion to three's linear working space).
    col.setStyle(typeof p === 'number' ? `#${p.toString(16).padStart(6, '0')}` : p, 'srgb-linear');
    out.push(new Vector3(col.r, col.g, col.b));
  }
  while (out.length < MAX_COLORS) out.push(out[out.length - 1]?.clone() ?? new Vector3());
  return out;
}

/** Post-processing effect: maps each pixel to the closest palette colour, with dithering. */
export class PixelPaletteEffect extends Effect {
  private _palette: PaletteInput;

  constructor({ palette = PALETTE_NUIT, dither = 1 }: { palette?: PaletteInput; dither?: number } = {}) {
    super('PixelPaletteEffect', FRAGMENT, {
      blendFunction: BlendFunction.SRC,
      uniforms: new Map<string, Uniform>([
        ['uPalette', new Uniform(toVectors(palette))],
        ['uCount', new Uniform(Math.min(MAX_COLORS, Math.max(1, palette.length)))],
        ['uDither', new Uniform(dither)],
      ]),
    });
    this._palette = palette;
  }

  get palette(): PaletteInput {
    return this._palette;
  }
  set palette(p: PaletteInput) {
    this._palette = p;
    this.uniforms.get('uPalette')!.value = toVectors(p);
    this.uniforms.get('uCount')!.value = Math.min(MAX_COLORS, Math.max(1, p.length));
  }

  get dither(): number {
    return this.uniforms.get('uDither')!.value as number;
  }
  set dither(v: number) {
    this.uniforms.get('uDither')!.value = v;
  }
}

/** <PixelPalette palette={…} dither={1} /> to place inside an <EffectComposer multisampling={0}>. */
export const PixelPalette = createEffectComponent<typeof PixelPaletteEffect, { palette?: PaletteInput; dither?: number }>(
  PixelPaletteEffect,
);

/* ------------------------------------------------------------------ */
/* Reduced frame rate                                                  */
/* ------------------------------------------------------------------ */

/** Frame rate of scenes with reduced animations (frames per second): motion there is slow. */
export const REDUCED_FPS = 20;

/**
 * To place in a frameloop="demand" scene: one frame every 1/fps s. fps null (or 0): nothing
 * is requested (static scene, or continuous loop handled by frameloop="always").
 */
export function useFixedRate(fps: number | null) {
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => {
    if (!fps) return;
    const id = window.setInterval(() => invalidate(), 1000 / fps);
    invalidate();
    return () => window.clearInterval(id);
  }, [fps, invalidate]);
}

/* ------------------------------------------------------------------ */
/* Pixelated canvas                                                    */
/* ------------------------------------------------------------------ */

/**
 * Watches for loss of the WebGL context. Placed inside the canvas: its listener is removed with
 * the scene, before @react-three/fiber itself releases the context on unmount
 * (forceContextLoss), which must not be mistaken for a failure.
 */
function ContextWatch({ onLost }: { onLost: () => void }) {
  const gl = useThree((s) => s.gl);
  useEffect(() => {
    const canvas = gl.domElement;
    canvas.addEventListener('webglcontextlost', onLost);
    return () => canvas.removeEventListener('webglcontextlost', onLost);
  }, [gl, onLost]);
  return null;
}

export interface PixelCanvasProps extends Omit<CanvasProps, 'dpr' | 'flat' | 'linear' | 'children' | 'gl'> {
  children?: ReactNode;
  /** Renderer parameters (antialias stays disabled). */
  gl?: Omit<WebGLRendererParameters, 'antialias'>;
  /** Size of a rendered pixel, in CSS pixels (integer recommended). 4 by default. */
  pixelSize?: number;
  /** Enforced palette (null: original colours). */
  palette?: PaletteInput | null;
  /** Dithering strength between the two neighbouring colours (0: flat colours only, 1: full dithering). */
  dither?: number;
  /** ACES tone mapping before the palette. */
  toneMapped?: boolean;
  /** Additional post-processing effects, applied before the palette. */
  effects?: ReactNode;
  /** WebGL context taken away by the browser: the canvas disappears, the caller shows a fallback. */
  onContextLost?: () => void;
  className?: string;
  style?: CSSProperties;
}

export function PixelCanvas({
  pixelSize = 4,
  palette = null,
  dither = 1,
  toneMapped = false,
  effects,
  onContextLost,
  children,
  className,
  style,
  gl,
  ...rest
}: PixelCanvasProps) {
  const ps = Math.max(1, pixelSize);
  const wrap = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState<{ w: number; h: number } | null>(null);

  // Context lost: the canvas is unmounted (a dead canvas would stay blank or broken on screen).
  const [lost, setLost] = useState(false);
  const lostCb = useRef(onContextLost);
  useEffect(() => {
    lostCb.current = onContextLost;
  }, [onContextLost]);
  const onLost = useCallback(() => {
    setLost(true);
    lostCb.current?.();
  }, []);

  // Canvas size rounded up to the next rendered pixel: each pixel is exactly ps CSS px.
  useLayoutEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const measure = () => {
      const r = el.getBoundingClientRect();
      const w = Math.max(ps, Math.ceil(r.width / ps) * ps);
      const h = Math.max(ps, Math.ceil(r.height / ps) * ps);
      setBox((b) => (b && b.w === w && b.h === h ? b : { w, h }));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ps]);

  const post = !!palette || !!effects || toneMapped;

  return (
    <div ref={wrap} className={className} style={{ position: 'relative', overflow: 'hidden', ...style }}>
      {box && !lost && (
        <div style={{ position: 'absolute', left: 0, top: 0, width: box.w, height: box.h, imageRendering: 'pixelated' }}>
          <Canvas
            {...rest}
            dpr={1 / ps}
            flat
            gl={{ powerPreference: 'high-performance', ...gl, antialias: false }}
          >
            <ContextWatch onLost={onLost} />
            {children}
            {post && (
              <EffectComposer multisampling={0}>
                {effects}
                {toneMapped && <ToneMapping mode={ToneMappingMode.ACES_FILMIC} />}
                {palette && <PixelPalette palette={palette} dither={dither} />}
              </EffectComposer>
            )}
          </Canvas>
        </div>
      )}
    </div>
  );
}
