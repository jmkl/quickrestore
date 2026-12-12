"use strict";
/**
 * Export pixels to PNG files and read them back.
 * Requires the `uxp` module.
 * @module photoshop/imaging
 */
const { requireStorage } = require("../core/host.js");
const { bytesToBase64, randomName } = require("../core/utils.js");

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 * @param {ReturnType<typeof import("./history.js").createHistory>} history
 */
function createImaging(host, modal, history) {
  const { app } = host;

  const target = { _ref: "layer", _enum: "ordinal", _value: "targetEnum" };

  /** Export the current layer to `<folder>/<name>.png` through Photoshop's quick export. */
  async function exportActiveLayerPng(folder) {
    await host.batchPlay([
      {
        _obj: "exportSelectionAsFileTypePressed",
        _target: target,
        fileType: "png",
        quality: 32,
        metadata: 0,
        destFolder: folder.nativePath,
        sRGB: true,
        openWindow: false,
        _options: { dialogOptions: "dontDisplay" },
      },
    ]);
  }

  /**
   * Snapshot of the *whole visible composite* as a new top layer, exported to PNG.
   *
   * @param {any} folder  UXP folder entry to write into
   * @param {object} [options]
   * @param {string} [options.prefix="SELECTED_"]  layer + file name prefix
   * @returns {Promise<{name: string, layer: any}>}  `name` is the PNG file name
   */
  async function captureComposite(folder, { prefix = "SELECTED_" } = {}) {
    await modal("Capture composite", async (ctx) => {
      await history.suspend(ctx, "Capture composite", async () => {
        const steps = [
          {
            _obj: "show",
            null: [target],
            toggleOptionsPalette: true,
          },
          {
            _obj: "set",
            _target: [{ _ref: "channel", _property: "selection" }],
            to: { _enum: "ordinal", _value: "allEnum" },
          },
          { _obj: "flattenImage" },
          { _obj: "copyEvent", copyHint: "pixels" },
        ];
        for (const step of steps) await host.batchPlay([step]);
      });
    });
    await history.undo();

    await modal("Paste composite", async () => {
      await host.batchPlay([
        {
          _obj: "paste",
          antiAlias: { _enum: "antiAliasType", _value: "antiAliasNone" },
          as: { _class: "pixel" },
        },
        {
          _obj: "move",
          _target: [target],
          to: { _ref: "layer", _enum: "ordinal", _value: "front" },
        },
      ]);
    });

    const layer = app.activeDocument.activeLayers[0];
    const base = `${prefix}${randomName()}`;
    await modal("Name layer", async () => {
      layer.name = base;
    });
    await modal("Export PNG", async () => {
      await exportActiveLayerPng(folder);
    });
    return { name: `${base}.png`, layer };
  }

  /**
   * Copy the *current pixel selection* of the flattened image to a new layer
   * and export it as PNG. (`pickCropImage` in the original.)
   *
   * @param {any} folder
   * @param {object} [options]
   * @param {string} [options.prefix="cropped_"]
   * @returns {Promise<{name: string, layer: any}>}
   */
  async function cropSelection(folder, { prefix = "cropped_" } = {}) {
    const base = `${prefix}${randomName()}`;
    let layer;
    await modal("Crop selection", async (ctx) => {
      await history.suspend(ctx, "Copy selection", async () => {
        await host.batchPlay([{ _obj: "flattenImage" }]);
        await host.batchPlay([{ _obj: "copyEvent", copyHint: "pixels" }]);
      });
    });
    await history.undo();

    await modal("Paste crop", async () => {
      await host.batchPlay([
        {
          _obj: "paste",
          inPlace: true,
          antiAlias: { _enum: "antiAliasType", _value: "antiAliasNone" },
          as: { _class: "pixel" },
          _isCommand: true,
        },
      ]);
      await host.batchPlay([
        {
          _obj: "set",
          _target: [{ _ref: "channel", _property: "selection" }],
          to: { _ref: "channel", _enum: "channel", _value: "transparencyEnum" },
          _isCommand: true,
        },
      ]);
      layer = app.activeDocument.activeLayers[0];
      layer.name = base;
      await exportActiveLayerPng(folder);
    });
    return { name: `${base}.png`, layer };
  }

  /**
   * Read a file entry as a base64 data URL.
   * @param {any} entry  UXP file entry
   * @param {string} [mime="image/png"]
   * @returns {Promise<string>}
   */
  async function toDataUrl(entry, mime = "image/png") {
    const storage = requireStorage(host);
    const bytes = await entry.read({ format: storage.formats.binary });
    return `data:${mime};base64,${bytesToBase64(bytes)}`;
  }

  return { captureComposite, cropSelection, toDataUrl };
}

module.exports = {
  createImaging,
};
