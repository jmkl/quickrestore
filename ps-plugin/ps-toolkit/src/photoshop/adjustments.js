"use strict";
/**
 * Adjustment layers.
 * @module photoshop/adjustments
 */

const DEFAULT_PRESET = { _enum: "presetKindType", _value: "presetKindDefault" };

/**
 * Descriptors for the `using.type` of a "make adjustmentLayer" call.
 * Add your own entries or pass a raw descriptor to `add()`.
 */
const ADJUSTMENT_TYPES = Object.freeze({
  curves: { _obj: "curves", presetKind: DEFAULT_PRESET },
  exposure: {
    _obj: "exposure",
    presetKind: DEFAULT_PRESET,
    exposure: 0,
    offset: 0,
    gammaCorrection: 1,
  },
  hueSaturation: {
    _obj: "hueSaturation",
    presetKind: DEFAULT_PRESET,
    colorize: false,
  },
  colorBalance: {
    _obj: "colorBalance",
    shadowLevels: [0, 0, 0],
    midtoneLevels: [0, 0, 0],
    highlightLevels: [0, 0, 0],
    preserveLuminosity: true,
  },
  colorLookup: { _class: "colorLookup" },
  gradientMap: {
    _obj: "gradientMapClass",
    gradientsInterpolationMethod: {
      _enum: "gradientInterpolationMethodType",
      _value: "perceptual",
    },
    gradient: {
      _obj: "gradientClassEvent",
      name: "Foreground to Background",
      gradientForm: { _enum: "gradientForm", _value: "customStops" },
      interfaceIconFrameDimmed: 4096,
      colors: [
        {
          _obj: "colorStop",
          color: { _obj: "RGBColor", red: 0, grain: 0, blue: 0 },
          type: { _enum: "colorStopType", _value: "userStop" },
          location: 0,
          midpoint: 50,
        },
        {
          _obj: "colorStop",
          color: { _obj: "RGBColor", red: 255, grain: 255, blue: 255 },
          type: { _enum: "colorStopType", _value: "userStop" },
          location: 4096,
          midpoint: 50,
        },
      ],
      transparency: [
        {
          _obj: "transferSpec",
          opacity: { _unit: "percentUnit", _value: 100 },
          location: 0,
          midpoint: 50,
        },
        {
          _obj: "transferSpec",
          opacity: { _unit: "percentUnit", _value: 100 },
          location: 4096,
          midpoint: 50,
        },
      ],
    },
  },
});

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createAdjustments(host, modal) {
  /**
   * Add an adjustment layer above the current layer.
   *
   * @param {keyof typeof ADJUSTMENT_TYPES | object} type  preset name or raw descriptor
   * @param {object} [options]
   * @param {boolean} [options.group=true]  wrap the new layer in a group (as the original did)
   * @returns {Promise<void>}
   */
  async function add(type, { group = true } = {}) {
    const descriptor = typeof type === "string" ? ADJUSTMENT_TYPES[type] : type;
    if (!descriptor) {
      throw new Error(
        `Unknown adjustment "${type}". Available: ${Object.keys(ADJUSTMENT_TYPES).join(", ")}`,
      );
    }
    await modal("Adjustment", async () => {
      const steps = [
        {
          _obj: "make",
          _target: [{ _ref: "adjustmentLayer" }],
          using: { _obj: "adjustmentLayer", type: descriptor },
        },
      ];
      if (group) {
        steps.push({
          _obj: "groupEvent",
          _target: [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }],
        });
      }
      await host.batchPlay(steps);
    });
  }

  return { add, types: ADJUSTMENT_TYPES };
}

module.exports = {
  ADJUSTMENT_TYPES,
  createAdjustments,
};
