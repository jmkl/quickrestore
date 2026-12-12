"use strict";
/**
 * Measured text-layer heights (px) for given font sizes (pt), as [fontSize, height] pairs.
 * Collected empirically from Photoshop; use them to pre-compute layouts without
 * round-tripping to the document.
 *
 * Add your own tables and pass them to `createFontHeightLookup()`.
 */

/** @type {ReadonlyArray<readonly [number, number]>} */
const UNI_SANS_METRICS = [
  [80, 59], [81, 59], [82, 60], [83, 61], [84, 61], [85, 62], [86, 63], [87, 64],
  [88, 64], [89, 65], [90, 66], [91, 66], [92, 67], [93, 68], [94, 69], [95, 69],
  [96, 70], [97, 71], [98, 71], [99, 72], [100, 73], [101, 74], [102, 75], [103, 76],
  [104, 76], [105, 76], [106, 78], [107, 79], [108, 79], [109, 80], [110, 81], [111, 81],
  [112, 81], [113, 83], [114, 84], [115, 83], [116, 85], [117, 86], [118, 86], [119, 87],
  [120, 88],
];

/** @type {ReadonlyArray<readonly [number, number]>} */
const ANTON_METRICS = [
  [80, 71], [82, 73], [84, 74], [86, 76], [88, 77], [90, 80], [92, 81], [94, 83],
  [96, 84], [98, 87], [100, 88], [102, 90], [104, 91], [106, 94], [108, 95], [110, 97],
  [112, 98], [114, 101], [116, 102], [118, 103],
];

/**
 * Build a lookup `(fontSize) => height` that linearly interpolates between
 * the nearest two samples of `table`. Values outside the table are clamped to
 * the first / last sample.
 *
 * @param {ReadonlyArray<readonly [number, number]>} table sorted ascending by font size
 * @returns {(fontSize: number) => number}
 */
function createFontHeightLookup(table) {
  if (!Array.isArray(table) || table.length === 0) {
    throw new TypeError("createFontHeightLookup: table must be a non-empty array");
  }
  return (fontSize) => {
    if (fontSize <= table[0][0]) return table[0][1];
    for (let i = 0; i < table.length - 1; i++) {
      const [s0, h0] = table[i];
      const [s1, h1] = table[i + 1];
      if (fontSize >= s0 && fontSize <= s1) {
        const ratio = (fontSize - s0) / (s1 - s0);
        return Math.round(h0 + ratio * (h1 - h0));
      }
    }
    return table[table.length - 1][1];
  };
}

const uniSansHeight = createFontHeightLookup(UNI_SANS_METRICS);
const antonHeight = createFontHeightLookup(ANTON_METRICS);

module.exports = {
  UNI_SANS_METRICS,
  ANTON_METRICS,
  createFontHeightLookup,
  uniSansHeight,
  antonHeight,
};
