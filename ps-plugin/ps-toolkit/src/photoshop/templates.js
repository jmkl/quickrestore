"use strict";
/**
 * Build a stack of text lines from a Photoshop template file.
 * @module photoshop/templates
 */
const { DEFAULT_TEXT_LAYER_NAME, TextAlign } = require("./text.js");

/**
 * @typedef {object} TemplateLine
 * @property {string} text
 * @property {number} fontSize      pt
 * @property {number} fontHeight    rendered height in px (from your font metrics)
 * @property {boolean} [italic]
 */

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 * @param {ReturnType<typeof import("./layers.js").createLayers>} layers
 * @param {ReturnType<typeof import("./smartObjects.js").createSmartObjects>} smartObjects
 * @param {ReturnType<typeof import("./text.js").createText>} text
 */
function createTemplates(host, modal, layers, smartObjects, text) {
  const { app } = host;

  /**
   * Place `templateEntry`, then fill its placeholder text layer with `lines`,
   * duplicating it once per line, stacking them from the bottom and finally
   * distributing the block.
   *
   * @param {any} templateEntry  UXP file entry of the template (.psd / .psb)
   * @param {TemplateLine[]} lines
   * @param {object} [options]
   * @param {string} [options.placeholderName="dcsmstext"]  name of the placeholder text layer inside the template
   * @param {string} [options.taggedName]   name given to each generated line (default {@link DEFAULT_TEXT_LAYER_NAME})
   * @param {number} [options.gap=10]       px between lines
   * @param {number} [options.padding=30]   px from the canvas edge
   * @param {number} [options.totalHeight]  total block height; default = sum of line heights + gaps
   * @param {number} [options.canvasHeight] default document height
   * @param {string} [options.align=TextAlign.LEFT]
   * @param {{regular: object, italic: object} | null} [options.fonts]
   *   when given, each line gets `fonts.italic` or `fonts.regular` (objects as for `text.setFont`)
   * @param {(phase: string, detail?: any) => void} [options.onProgress]
   */
  async function applyTextTemplate(
    templateEntry,
    lines,
    {
      placeholderName = "dcsmstext",
      taggedName = DEFAULT_TEXT_LAYER_NAME,
      gap = 10,
      padding = 30,
      totalHeight,
      canvasHeight,
      align = TextAlign.LEFT,
      fonts = null,
      onProgress = () => {},
    } = {},
  ) {
    const height = canvasHeight ?? app.activeDocument.height;
    const total =
      totalHeight ??
      lines.reduce((sum, l) => sum + l.fontHeight, 0) + gap * Math.max(0, lines.length - 1);

    onProgress("place", templateEntry.name);
    await smartObjects.place(templateEntry, { linked: true, convertToLayers: true });

    const placeholder = layers.findByName(placeholderName)[0];
    if (!placeholder) {
      throw new Error(`applyTextTemplate: placeholder layer "${placeholderName}" not found in template`);
    }
    await layers.selectById(placeholder.id);

    let y = height - total - padding;
    for (const [i, line] of lines.entries()) {
      onProgress("line", line.text);
      const active = app.activeDocument.activeLayers[0];

      await modal("Write text line", async () => {
        active.textItem.characterStyle.size = line.fontSize;
        active.textItem.contents = line.text;
        active.name = taggedName;
      });
      if (fonts) await text.setFont(line.italic ? fonts.italic : fonts.regular);

      await modal("Position text line", async () => {
        const b = active.boundsNoEffects;
        await active.translate(-b.left + padding, y - b.top);
      });
      y += line.fontHeight + gap;

      if (i < lines.length - 1) await layers.duplicate(active);
    }

    await text.distribute({ layerName: taggedName, padding, align, canvasHeight: height });
    onProgress("done");
  }

  return { applyTextTemplate };
}

module.exports = {
  createTemplates,
};
