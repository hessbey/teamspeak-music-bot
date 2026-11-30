// Composition of the landscape depending on the screen format. The centre and top stay calm (sky,
// low hills): the page content sits there. The village and its tavern cling to the left edge, the
// castle to the right edge; on a narrow screen (phone in portrait), they shrink to fit.

/** Vertical field of view of the camera (degrees): narrow, for a gentle, almost 2D perspective. */
export const FOV = 30;
/** Camera: on high ground, looking almost horizontally (the sky fills the top of the screen). */
export const CAM = { x: 0, y: 9, z: 40 } as const;
export const TARGET = { x: 0, y: 6.6, z: 0 } as const;

export interface Anchor {
  x: number;
  z: number;
  /** Overall scale (1 on a wide screen). */
  s: number;
}

export interface Layout {
  aspect: number;
  /** Visible half-width at depth z. */
  halfWidth: (z: number) => number;
  village: Anchor;
  castle: Anchor;
  mill: Anchor;
  /** Grove in the foreground, on the right. */
  grove: Anchor;
  /** Sheep pen, in the foreground right of the centre. */
  meadow: Anchor;
  /** Height the camera aims at: higher in portrait (the landscape goes down under the content). */
  lookY: number;
  /**
     * Discreet stars below this limit, in screen coordinates (0…1, on either side of the centre):
     * the page column widened by STAR_PAD on each side, so that no bright star sticks to the start
     * or end of a line of text. Beyond 1 (narrow margins, phone): all stars are discreet. 0 on the
     * sign-in screen (the sign is opaque).
     */
  dimEdge: number;
  /**
     * Sun or moon: position in screen coordinates (-1…1) and scale. null: no sun or moon (pages on
     * a narrow screen, where it would pass behind the texts; the moon has the night text colour).
     */
  orb: { x: number; y: number; scale: number } | null;
  /**
     * Desired flight height of the birds (screen coordinate): below the header on the pages, above
     * the sign on the sign-in screen. For each flock, the nearest free height is chosen (Sky.tsx).
     */
  birdsY: number;
}

const TAN = Math.tan((FOV / 2) * (Math.PI / 180));

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** Maximum width of the page column (.page in styles/globals.css: 1240 px, 16 px margins). */
const PAGE_MAX = 1240;
const PAGE_PAD = 16;
/** Strip (CSS px) on either side of the page column where stars stay discreet. */
const STAR_PAD = 32;
/** Minimum side margin (CSS px) to place the sun or moon there on the pages. */
const WIDE_MARGIN = 96;
/** Distance of the sun or moon in front of the camera and radius of its drawing (sun rays included). */
export const D_ORB = 120;
export const ORB_R = 3.4;

export function computeLayout(width: number, height: number, variant: 'login' | 'app'): Layout {
  const w = Math.max(1, width);
  const h = Math.max(1, height);
  const aspect = w / h;
  const a = clamp(aspect, 0.3, 4);
  const halfWidth = (z: number) => (CAM.z - z) * TAN * a;
  // On a narrow screen, buildings shrink (down to half) to keep both the village and the castle.
  const s = clamp(a / 1.5, 0.5, 1);
  const vz = 0;
  const cz = -16;
  const vs = s * 0.82;
  const village = { x: -halfWidth(vz) + 6.2 * vs, z: vz, s: vs };
  const castle = { x: halfWidth(cz) - 7.6 * s, z: cz, s };
  // Windmill: on a mound behind the village, set back.
  const mz = -16;
  const mill = { x: -halfWidth(mz) * (a < 1 ? 0.55 : 0.6), z: mz, s };
  const grove = { x: halfWidth(8) - 1.2 * s, z: 8, s: s * 0.9 };
  const meadow = { x: halfWidth(5) * (a < 1 ? 0.3 : 0.36), z: 5, s: s * 0.85 };
  const lookY = TARGET.y + (a < 1 ? 3.2 * (1 - a) + 0.8 : 0);
  const app = variant === 'app';
  // Page column and side margins (in CSS pixels, then the column edge in screen coordinates).
  const margin = app ? (w - Math.min(w, PAGE_MAX)) / 2 + PAGE_PAD : w / 2;
  const edge = app ? 1 - (2 * margin) / w : 0;
  const dimEdge = app ? 1 - (2 * (margin - STAR_PAD)) / w : 0;
  // Sun or moon: on the sign-in screen, at the top right (above the sign and between its chains on
  // a phone); on the pages, in the left margin if it is wide enough, otherwise none.
  const pxPerUnit = h / 2 / (D_ORB * TAN);
  const base = Math.max(0.7, s);
  let orb: Layout['orb'];
  if (!app) orb = a < 1 ? { x: 0, y: 0.78, scale: base } : { x: 0.74, y: 0.66, scale: base };
  else if (margin >= WIDE_MARGIN) {
    const fit = (margin - 32) / 2 / (ORB_R * pxPerUnit);
    orb = { x: -(1 + edge) / 2, y: 0.62, scale: Math.min(base, fit) };
  } else orb = null;
  const birdsY = app ? 0.74 : 0.34;
  return { aspect: a, halfWidth, village, castle, mill, grove, meadow, dimEdge, orb, birdsY, lookY };
}
