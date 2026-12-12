"use strict";
/**
 * Three-colour gradient fills.
 * @module photoshop/gradient
 */
const { hexToRgb } = require("../core/utils.js");

const SCALE = 4096; // Photoshop gradient stop locations run 0..4096

const stop = (rgb, location) => ({
  _obj: "colorStop",
  color: { _obj: "RGBColor", red: rgb[0], grain: rgb[1], blue: rgb[2] },
  type: { _enum: "colorStopType", _value: "userStop" },
  location,
  midpoint: 50,
});

/**
 * Build the descriptor that sets a linear 3-colour gradient with hard-ish
 * transitions at `posA` and `posB` (both 0..4096). Pure function.
 *
 * @param {[number,number,number]} top
 * @param {[number,number,number]} mid
 * @param {[number,number,number]} bottom
 * @param {number} posA
 * @param {number} posB
 */
function buildTriColorDescriptor(top, mid, bottom, posA, posB) {
  return {
    _obj: "set",
    _target: [{ _ref: "contentLayer", _enum: "ordinal", _value: "targetEnum" }],
    to: {
      _obj: "gradientLayer",
      gradientsInterpolationMethod: {
        _enum: "gradientInterpolationMethodType",
        _value: "perceptual",
      },
      angle: { _unit: "angleUnit", _value: -90 },
      type: { _enum: "gradientType", _value: "linear" },
      scale: { _unit: "percentUnit", _value: 100 },
      gradient: {
        _obj: "gradientClassEvent",
        name: "Custom",
        gradientForm: { _enum: "gradientForm", _value: "customStops" },
        interfaceIconFrameDimmed: 0,
        colors: [
          stop(top, 0),
          stop(top, posA - 1),
          stop(mid, posA),
          stop(mid, posB),
          stop(bottom, posB + 1),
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
            location: SCALE,
            midpoint: 50,
          },
        ],
      },
    },
  };
}

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 * @param {ReturnType<typeof import("./layers.js").createLayers>} layers
 */
function createGradient(host, modal, layers) {
  const { app, constants } = host;
  let guideTimer;

  /**
   * Fill a gradient layer with three colours.
   *
   * @param {object} config
   * @param {[string,string,string]} config.colors     hex colours top, middle, bottom
   * @param {[number,number]} config.positions         the two transition points, 0..4096
   * @param {object} [options]
   * @param {string} [options.layerName="colorfill"]   name of the gradient fill layer to edit
   * @param {number} [options.canvasHeight]            for guide placement; default document height
   * @param {boolean} [options.showGuides=true]        draw two guides at the transitions
   * @param {number} [options.guideTimeout=2000]       ms until the guides are removed (0 = keep)
   * @param {boolean} [options.lock=true]              lock the layer afterwards
   * @throws if the named layer does not exist
   */
  async function applyTriColor(
    config,
    {
      layerName = "colorfill",
      canvasHeight,
      showGuides = true,
      guideTimeout = 2000,
      lock = true,
    } = {},
  ) {
    const [top, mid, bottom] = config.colors.map(hexToRgb);
    const [posA, posB] = config.positions;
    const height = canvasHeight ?? app.activeDocument.height;

    const target = layers.findByName(layerName)[0];
    if (!target) throw new Error(`applyTriColor: layer "${layerName}" not found`);

    if (showGuides) {
      await modal("Add guides", async () => {
        const { guides } = app.activeDocument;
        guides.removeAll();
        guides.add(constants.Direction.HORIZONTAL, Math.floor((posA / SCALE) * height));
        guides.add(constants.Direction.HORIZONTAL, Math.floor((posB / SCALE) * height));
      });
    }

    await modal("Apply colours", async () => {
      const layerRef = { _ref: "layer", _id: target.id };
      const current = [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }];
      await host.batchPlay([
        { _obj: "select", _target: layerRef },
        {
          _obj: "applyLocking",
          _target: current,
          layerLocking: { _obj: "layerLocking", protectAll: false },
        },
      ]);
      await host.batchPlay([buildTriColorDescriptor(top, mid, bottom, posA, posB)]);
      if (lock) {
        await host.batchPlay([
          {
            _obj: "applyLocking",
            _target: current,
            layerLocking: { _obj: "layerLocking", protectAll: true },
          },
        ]);
      }
    });

    if (showGuides && guideTimeout > 0) {
      clearTimeout(guideTimer);
      guideTimer = setTimeout(() => {
        modal("Remove guides", async () => {
          app.activeDocument.guides.removeAll();
        }).catch(() => {});
      }, guideTimeout);
    }
  }

  return { applyTriColor };
}

module.exports = {
  buildTriColorDescriptor,
  createGradient,
};
