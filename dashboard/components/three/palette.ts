// Landscape colours, by day (light theme) and by night (dark theme). Only colours from the
// PixelCanvas palettes PALETTE_JOUR / PALETTE_NUIT: the result stays in pure flat colours, with
// no stray dithering. Each material has three tones (light, base, shadow), chosen face by face
// depending on the light.

import { PIXEL_COLORS as C } from '@/components/fx/pixel';

/** Three tones of a material: lit face, neutral face, shaded face. */
export type Ramp = readonly [string, string, string];

export interface Theme {
  night: boolean;
  /** Foreground grass. */
  grass: Ramp;
  /** Middle hills. */
  hills: Ramp;
  /** Distant hills (atmospheric perspective). */
  hillsFar: Ramp;
  /** Most distant ridge, almost a silhouette. */
  ridge: Ramp;
  path: Ramp;
  /** Wheat fields. */
  field: Ramp;
  /** Snow on the peaks. */
  snow: Ramp;
  stone: Ramp;
  /** Daub of the half-timbered houses. */
  plaster: Ramp;
  timber: Ramp;
  roofRed: Ramp;
  roofThatch: Ramp;
  roofSlate: Ramp;
  leaves: Ramp;
  pine: Ramp;
  trunk: Ramp;
  cloud: Ramp;
  smoke: Ramp;
  /** Windows (dark by day, lit at night). */
  window: string;
  /** Windows turned off at night (the village goes to bed). */
  windowOff: string;
  door: string;
  /** Sun or moon. */
  orb: string;
  /** Moon spots / sun highlight. */
  orbSpot: string;
  stars: readonly string[];
  /** Discreet stars: behind the page column, where bright dots would look like accents. */
  starsDim: readonly string[];
  /** Sheep wool, head and legs. */
  wool: Ramp;
  woolDark: Ramp;
  /** Wild flowers. */
  flowers: readonly string[];
  bird: string;
  /** Colours of the pennants and flags. */
  flags: readonly string[];
  /** Music notes: fill and outline. */
  note: string;
  noteEdge: string;
  /** Firework colours. */
  sparks: readonly string[];
  rope: string;
  lantern: string;
  /** Flickering lantern (at night). */
  lanternDim: string;
}

export const DAY: Theme = {
  night: false,
  grass: [C.herbe2, C.herbe1, C.herbe0],
  hills: [C.herbe2, C.herbe1, C.herbe0],
  hillsFar: [C.herbe2, C.herbe2, C.herbe1],
  ridge: [C.ciel1, C.ciel0, C.azur],
  path: [C.parchemin2, C.parchemin0, C.ocre],
  field: [C.paille, C.miel, C.ocre],
  snow: [C.creme, C.creme, C.ciel1],
  stone: [C.pierre3, C.pierre2, C.pierre1],
  plaster: [C.creme, C.parchemin2, C.parchemin0],
  timber: [C.bois6, C.bois5, C.bois2],
  roofRed: [C.rouge2, C.rouge1, C.rouge0],
  roofThatch: [C.miel, C.ocre, C.bois5],
  roofSlate: [C.azur, C.marine, C.marine],
  leaves: [C.herbe1, C.herbe0, C.sapin],
  pine: [C.herbe0, C.sapin, C.sapin],
  trunk: [C.bois6, C.bois5, C.bois2],
  cloud: [C.creme, C.creme, C.ciel1],
  smoke: [C.creme, C.creme, C.pierre3],
  window: C.bois2,
  windowOff: C.bois2,
  door: C.bois5,
  orb: C.paille,
  orbSpot: C.miel,
  stars: [],
  starsDim: [],
  wool: [C.creme, C.parchemin2, C.parchemin0],
  woolDark: [C.bois2, C.brou, C.brou],
  flowers: [C.rouge2, C.paille, C.creme],
  bird: C.brou,
  flags: [C.rouge1, C.miel, C.azur, C.creme],
  note: C.rouge1,
  noteEdge: C.brou,
  sparks: [C.rouge2, C.miel, C.azur, C.creme],
  rope: C.brou,
  lantern: C.miel,
  lanternDim: C.miel,
};

export const NIGHT: Theme = {
  night: true,
  grass: [C.herbe0, C.sapin, C.nuit2],
  hills: [C.herbe0, C.sapin, C.nuit2],
  hillsFar: [C.nuit3, C.nuit3, C.nuit2],
  ridge: [C.nuit4, C.nuit3, C.nuit2],
  path: [C.bois4, C.bois3, C.bois2],
  field: [C.bois4, C.bois3, C.bois2],
  // Moonlit snow, dark enough for page text laid in front of it to stay readable.
  snow: [C.ardoise, C.pierre0, C.nuit4],
  stone: [C.pierre1, C.pierre0, C.nuit3],
  plaster: [C.pierre2, C.pierre1, C.pierre0],
  timber: [C.bois3, C.bois2, C.bois1],
  roofRed: [C.rouge1, C.vin, C.bois1],
  roofThatch: [C.bois4, C.bois3, C.bois2],
  roofSlate: [C.ardoise, C.nuit4, C.nuit3],
  leaves: [C.herbe0, C.sapin, C.nuit1],
  pine: [C.sapin, C.nuit2, C.nuit1],
  trunk: [C.bois3, C.bois2, C.bois1],
  cloud: [C.nuit4, C.nuit3, C.nuit3],
  // Night smoke in close tones: faces with too much contrast would look like piles of pebbles.
  smoke: [C.pierre1, C.pierre1, C.pierre0],
  window: C.miel,
  windowOff: C.bois1,
  door: C.bois2,
  orb: C.parchemin2,
  orbSpot: C.pierre2,
  stars: [C.parchemin2, C.paille, C.pierre2],
  starsDim: [C.ardoise, C.pierre1, C.ardoise],
  wool: [C.pierre2, C.pierre1, C.pierre0],
  woolDark: [C.bois1, C.encre, C.encre],
  flowers: [C.vin, C.bois4, C.pierre1],
  bird: C.encre,
  flags: [C.rouge1, C.miel, C.parchemin2, C.rouge2],
  note: C.paille,
  noteEdge: C.bois1,
  sparks: [C.miel, C.rouge2, C.paille, C.parchemin2],
  rope: C.bois1,
  lantern: C.miel,
  lanternDim: C.ocre,
};

/**
 * Christmas theme: the same landscape under snow. Faces turned towards the sky (light tone) turn
 * white, the others keep their material: snow on the roofs, hedges and fir trees, white meadows
 * and hills. At night, moonlit slate-blue snow (like the peaks of NIGHT): the titles laid in
 * front keep the contrast of the original green meadow (straw 5.2:1, parchment 5.7:1 on slate).
 */
export function hiver(t: Theme): Theme {
  if (t.night) {
    const n = C.ardoise;
    return {
      ...t,
      grass: [n, C.nuit4, C.nuit3],
      hills: [n, C.nuit4, C.nuit3],
      hillsFar: [C.nuit4, C.nuit3, C.nuit2],
      ridge: [C.nuit4, C.nuit3, C.nuit2],
      field: [n, C.pierre0, C.nuit4],
      path: [C.pierre0, C.nuit4, C.nuit3],
      snow: [n, C.pierre0, C.nuit4],
      roofRed: [n, C.vin, C.bois1],
      roofThatch: [n, C.bois3, C.bois2],
      roofSlate: [n, C.nuit4, C.nuit3],
      leaves: [n, C.sapin, C.nuit1],
      pine: [n, C.sapin, C.nuit1],
      flowers: [C.rouge1, C.pierre0, C.nuit4],
      flags: [C.rouge1, C.miel, C.herbe0, C.parchemin2],
      sparks: [C.rouge2, C.miel, C.herbe0, C.parchemin2],
    };
  }
  const n = C.creme;
  return {
    ...t,
    grass: [n, n, C.ciel1],
    hills: [n, n, C.ciel1],
    hillsFar: [n, C.ciel1, C.ciel0],
    field: [n, C.parchemin2, C.parchemin0],
    path: [C.parchemin2, C.parchemin0, C.pierre2],
    snow: [n, n, C.ciel1],
    roofRed: [n, C.rouge1, C.rouge0],
    roofThatch: [n, C.ocre, C.bois5],
    roofSlate: [n, C.marine, C.marine],
    leaves: [n, C.herbe0, C.sapin],
    pine: [n, C.herbe0, C.sapin],
    flowers: [C.rouge1, C.ciel1, C.creme],
    flags: [C.rouge1, C.herbe0, C.miel, C.creme],
    sparks: [C.rouge2, C.miel, C.herbe1, C.creme],
  };
}
