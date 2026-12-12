"use strict";
/**
 * Align selected layers.
 * @module photoshop/align
 */

/** Values accepted by `align.run()` (Photoshop's `alignDistributeSelector`). */
const AlignMode = Object.freeze({
  LEFT: "ADSLefts",
  RIGHT: "ADSRights",
  CENTER_HORIZONTAL: "ADSCentersH",
  TOP: "ADSTops",
  BOTTOM: "ADSBottoms",
  CENTER_VERTICAL: "ADSCentersV",
});

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createAlign(host, modal) {
  /**
   * @param {string} mode        one of {@link AlignMode}
   * @param {boolean} [toCanvas=false]  align to the canvas instead of to the selection
   */
  async function run(mode, toCanvas = false) {
    await modal("Align", async () => {
      await host.batchPlay([
        {
          _obj: "align",
          _target: [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }],
          using: { _enum: "alignDistributeSelector", _value: mode },
          alignToCanvas: toCanvas,
        },
      ]);
    });
  }

  return {
    run,
    left: (toCanvas = false) => run(AlignMode.LEFT, toCanvas),
    right: (toCanvas = false) => run(AlignMode.RIGHT, toCanvas),
    top: (toCanvas = false) => run(AlignMode.TOP, toCanvas),
    bottom: (toCanvas = false) => run(AlignMode.BOTTOM, toCanvas),
    centerHorizontal: (toCanvas = false) => run(AlignMode.CENTER_HORIZONTAL, toCanvas),
    centerVertical: (toCanvas = false) => run(AlignMode.CENTER_VERTICAL, toCanvas),
    Mode: AlignMode,
  };
}

module.exports = {
  AlignMode,
  createAlign,
};
