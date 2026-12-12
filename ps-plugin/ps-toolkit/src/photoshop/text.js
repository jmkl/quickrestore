"use strict";
/**
 * Stacks of tagged text layers: list, arrange, distribute, restyle.
 *
 * "Tagged" means layers that share an exact name (default `"dcsmstext_tamper"`,
 * the tag used by the original plugin). Pass `layerName` to use your own.
 * @module photoshop/text
 */
const { mapRange } = require("../core/utils.js");
const { uniSansHeight } = require("../data/fontMetrics.js");

const DEFAULT_TEXT_LAYER_NAME = "dcsmstext_tamper";

/** Horizontal alignment values for `distribute()`. */
const TextAlign = Object.freeze({
  LEFT: "ADSLefts",
  CENTER: "ADSCentersH",
  RIGHT: "ADSRights",
});

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 * @param {ReturnType<typeof import("./layers.js").createLayers>} layers
 * @param {ReturnType<typeof import("./align.js").createAlign>} align
 */
function createText(host, modal, layers, align) {
  const { app } = host;

  /**
   * Read tagged text layers, sorted top -> bottom.
   *
   * @param {object} [options]
   * @param {string} [options.layerName]
   * @returns {Promise<Array<{index: number, layerId: number, text: string, top: number}>>}
   */
  async function listTagged({ layerName = DEFAULT_TEXT_LAYER_NAME } = {}) {
    const rows = await layers.list(["boundsNoEffects", "textKey"]);
    return rows
      .filter((row) => row.name === layerName)
      .map((row) => ({
        layerId: row.layerID,
        text: row.textKey?.textKey ?? "",
        top: row.boundsNoEffects.top._value,
      }))
      .sort((a, b) => a.top - b.top)
      .map((row, index) => ({ index, ...row }));
  }

  /**
   * Vertical positions of tagged layers re-scaled to another range
   * (default: 0..720 canvas px -> 0..4096 gradient units).
   *
   * @param {object} [options]
   * @param {string} [options.layerName]
   * @param {number} [options.canvasHeight]  default document height
   * @param {number} [options.scale=4096]
   * @returns {Promise<number[]>}
   */
  async function pipRanges({ layerName, canvasHeight, scale = 4096 } = {}) {
    const height = canvasHeight ?? app.activeDocument.height;
    const items = await listTagged({ layerName });
    return items.map((item) => mapRange(item.top, height, scale));
  }

  /**
   * Stack tagged layers bottom-up with a gap between them, left aligned to `padding`.
   * Heights come from `heightOf(fontSize)` (a font-metrics lookup) rather than
   * from Photoshop, which is what the original did.
   *
   * @param {object} [options]
   * @param {string} [options.layerName]
   * @param {number} [options.gap=10]
   * @param {number} [options.padding=30]
   * @param {number} [options.canvasHeight]  default document height
   * @param {(fontSize: number) => number} [options.heightOf]  default Uni Sans metrics
   */
  async function arrange({
    layerName = DEFAULT_TEXT_LAYER_NAME,
    gap = 10,
    padding = 30,
    canvasHeight,
    heightOf = uniSansHeight,
  } = {}) {
    const targets = layers.findByName(layerName);
    if (!targets.length) return;
    targets.sort((a, b) => a.boundsNoEffects.top - b.boundsNoEffects.top);

    const sizeOf = (layer) => layer.textItem.characterStyle.size;
    const total =
      targets.reduce((sum, layer) => sum + heightOf(sizeOf(layer)) + gap, 0) + padding;

    let y = (canvasHeight ?? app.activeDocument.height) - total;
    for (const layer of targets) {
      await layers.selectById(layer.id);
      const { top, left } = layer.boundsNoEffects;
      await modal("Arrange text", async () => {
        await layer.translate(-left + padding, y - top);
      });
      y += heightOf(sizeOf(layer)) + gap;
    }
  }

  /**
   * Scale the tagged layers (as one block) to fit the canvas width minus
   * `padding` on each side, pin the block to the bottom and align it.
   *
   * @param {object} [options]
   * @param {string} [options.layerName]
   * @param {number} [options.padding=30]
   * @param {string} [options.align=TextAlign.LEFT]
   * @param {number} [options.canvasWidth]   default document width
   * @param {number} [options.canvasHeight]  default document height
   */
  async function distribute({
    layerName = DEFAULT_TEXT_LAYER_NAME,
    padding = 30,
    align: alignment = TextAlign.LEFT,
    canvasWidth,
    canvasHeight,
  } = {}) {
    const width = canvasWidth ?? app.activeDocument.width;
    const height = canvasHeight ?? app.activeDocument.height;
    const targets = layers.findByName(layerName);
    if (!targets.length) return;

    await layers.deselectAll();
    await layers.selectByIds(targets.map((l) => l.id));

    // 1. scale the widest layer so the block spans the canvas
    const before = layers.getCombinedBounds();
    const percent = ((width - padding * 2) / before.width) * 100;
    await modal("Scale text block", async () => {
      if (before.widest) await before.widest.scale(percent, percent);
    });

    // 2. move the block to bottom-left with padding
    await modal("Position text block", async () => {
      const after = layers.getCombinedBounds();
      const first = app.activeDocument.activeLayers[0];
      if (!after.widest) return;
      const dx = -(after.widest.boundsNoEffects.left - padding);
      const dy = -first.boundsNoEffects.top + (height - after.height - padding);
      await after.widest.translate(dx, dy);
    });

    // 3. align inside the block
    await align.run(alignment, false);
  }

  /**
   * Change the font of the active text layer.
   *
   * @param {object} font
   * @param {string} font.postScriptName  e.g. "UniSansHeavyItalicCAPS"
   * @param {string} font.family          e.g. "Uni Sans"
   * @param {string} font.style           e.g. "Heavy Italic CAPS"
   */
  async function setFont({ postScriptName, family, style }) {
    await modal("Set font", async () => {
      await host.batchPlay([
        {
          _obj: "set",
          _target: [
            { _ref: "property", _property: "textStyle" },
            { _ref: "textLayer", _enum: "ordinal", _value: "targetEnum" },
          ],
          to: {
            _obj: "textStyle",
            textOverrideFeatureName: 808465457,
            typeStyleOperationType: 3,
            fontPostScriptName: postScriptName,
            fontName: family,
            fontStyleName: style,
            fontScript: 0,
            fontTechnology: 0,
            fontAvailable: true,
          },
        },
      ]);
    });
  }

  /**
   * Measure text-layer height for a range of font sizes (use this to build
   * your own table for `createFontHeightLookup`). Changes the active text
   * layer's size - run it on a scratch layer and undo afterwards.
   *
   * @param {number} from
   * @param {number} to  inclusive
   * @returns {Promise<Array<[number, number]>>} `[fontSize, height]` pairs
   */
  async function measureHeights(from, to) {
    const out = [];
    for (let size = from; size <= to; size++) {
      await modal("Measure font", async () => {
        const layer = app.activeDocument.activeLayers[0];
        layer.textItem.characterStyle.size = size;
        const b = app.activeDocument.activeLayers[0].boundsNoEffects;
        out.push([size, b.bottom - b.top]);
      });
    }
    return out;
  }

  return { listTagged, pipRanges, arrange, distribute, setFont, measureHeights };
}

module.exports = {
  DEFAULT_TEXT_LAYER_NAME,
  TextAlign,
  createText,
};
