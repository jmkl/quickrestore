"use strict";
/**
 * Pixel selection (marquee) helpers.
 * @module photoshop/selection
 */

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createSelection(host, modal) {
  return {
    /**
     * Read the current pixel selection.
     *
     * @returns {Promise<{active: boolean, bounds: {top: number, bottom: number, left: number, right: number}}>}
     *   `active` is `true` when a selection with width > 0 exists.
     *   (Was `selection_mode` in the original plugin.)
     */
    async getBounds() {
      const result = await host.batchPlay([
        {
          _obj: "get",
          _target: [
            { _property: "selection" },
            { _ref: "document", _enum: "ordinal", _value: "targetEnum" },
          ],
        },
      ]);
      const s = result?.[0]?.selection;
      if (!s) {
        return { active: false, bounds: { top: 0, bottom: 0, left: 0, right: 0 } };
      }
      return {
        active: s.right._value - s.left._value > 0,
        bounds: {
          top: s.top._value,
          bottom: s.bottom._value,
          right: s.right._value,
          left: s.left._value,
        },
      };
    },

    /** Select the whole canvas. */
    async selectAll() {
      await modal("Select all", async () => {
        await host.batchPlay([
          {
            _obj: "set",
            _target: [{ _ref: "channel", _property: "selection" }],
            to: { _enum: "ordinal", _value: "allEnum" },
          },
        ]);
      });
    },

    /** Remove the pixel selection. */
    async clear() {
      await modal("Deselect pixels", async () => {
        await host.batchPlay([
          {
            _obj: "set",
            _target: [{ _ref: "channel", _property: "selection" }],
            to: { _enum: "ordinal", _value: "none" },
          },
        ]);
      });
    },
  };
}

module.exports = {
  createSelection,
};
