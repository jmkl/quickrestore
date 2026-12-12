"use strict";
/**
 * Placing files and converting layers to (linked) smart objects.
 * Requires the `uxp` module (file tokens).
 * @module photoshop/smartObjects
 */
const { requireStorage } = require("../core/host.js");
const { findNested, nextIndex, randomName } = require("../core/utils.js");

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createSmartObjects(host, modal) {
  const { app } = host;

  /**
   * Place a file into the active document.
   *
   * @param {any} entry  UXP file entry
   * @param {object} [options]
   * @param {boolean} [options.linked=true]          place as *linked* smart object
   * @param {boolean} [options.convertToLayers=false] unpack the smart object into normal layers
   */
  async function place(entry, { linked = true, convertToLayers = false } = {}) {
      const storage = requireStorage(host);
    if (!entry) throw new TypeError("smartObjects.place: entry is required");
    await modal("Place file", async () => {
      await host.batchPlay([
        {
          _obj: "placeEvent",
          null: {
            _path: storage.localFileSystem.createSessionToken(entry),
            _kind: "local",
          },
          linked,
        },
      ]);
    });
    if (convertToLayers) {
      await modal("Convert to layers", async () => {
        await host.batchPlay([{ _obj: "placedLayerConvertToLayers" }]);
      });
    }
  }

  /**
   * Place a file, scale it to a target height and move it to the target's
   * top-left corner. (`appendLinkedObjectResize` in the original.)
   *
   * @param {any} entry
   * @param {{top:number,left:number,bottom:number,right:number}} bounds
   *   target rectangle. If its width is 0 (no selection) the image is scaled to
   *   `fallbackHeight` and moved to `bounds.left/top`.
   * @param {object} [options]
   * @param {number} [options.fallbackHeight]  defaults to the document height
   * @param {boolean} [options.linked=true]
   */
  async function placeFitted(entry, bounds, { fallbackHeight, linked = true } = {}) {
    const hasTarget = bounds.right - bounds.left > 0;
    await place(entry, { linked });

    const targetHeight = hasTarget
      ? bounds.bottom - bounds.top
      : (fallbackHeight ?? app.activeDocument.height);

    const layer = app.activeDocument.activeLayers[0];
    const currentHeight = layer.boundsNoEffects.height ??
      layer.boundsNoEffects.bottom - layer.boundsNoEffects.top;
    const percent = (targetHeight / currentHeight) * 100;

    await modal("Scale placed file", async () => {
      await app.activeDocument.activeLayers[0].scale(
        percent,
        percent,
        host.constants.AnchorPosition.MIDDLECENTER,
      );
    });
    await modal("Move placed file", async () => {
      const l = app.activeDocument.activeLayers[0];
      const b = l.boundsNoEffects;
      await l.translate(bounds.left - b.left, bounds.top - b.top);
    });
  }

  /**
   * Convert the active layer into an (embedded) smart object unless it already is one.
   * @returns {Promise<boolean>} `true` if a conversion happened
   */
  async function convertToSmartObject() {
    const layer = app.activeDocument.activeLayers[0];
    if (!layer || layer.kind === "smartObject") return false;
    await modal("Convert to smart object", async () => {
      await host.batchPlay([{ _obj: "newPlacedLayer" }]);
    });
    return true;
  }

  /**
   * Convert the active layer(s) into a smart object that is *linked* to a new
   * empty file created in `folder` (the file is filled when you edit contents).
   *
   * Merges `linkedTempFolder` + `currentLayerToSmartObject` of the original.
   *
   * @param {any} folder  UXP folder entry
   * @param {object} [options]
   * @param {string} [options.fileName]  defaults to a random name
   * @returns {Promise<any>} the created file entry
   */
  async function convertToLinked(folder, { fileName = randomName() } = {}) {
    const storage = requireStorage(host);
    const layers = app.activeDocument.activeLayers;
    const file = await folder.createFile(fileName, { overwrite: true });
    const token = storage.localFileSystem.createSessionToken(file);
    const needsSmartObject = layers.length !== 1 || layers[0].kind !== "smartObject";

    await modal("Link smart object", async () => {
      if (needsSmartObject) await host.batchPlay([{ _obj: "newPlacedLayer" }]);
      await host.batchPlay([
        {
          _obj: "placedLayerConvertToLinked",
          _target: [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }],
          using: { _path: token, _kind: "local" },
        },
      ]);
    });
    return file;
  }

  /**
   * Turn the active layer into a numbered linked `.psb` file:
   * `<baseName>_0.psb`, `<baseName>_1.psb`, ... The layer is renamed to the file name.
   *
   * @param {any} folder    UXP folder entry that holds the .psb files
   * @param {string} baseName
   * @returns {Promise<{name: string, path: string | undefined} | undefined>}
   *   `undefined` if there is no active layer
   */
  async function layerToLinkedFile(folder, baseName) {
    const storage = requireStorage(host);
    const layer = app.activeDocument.activeLayers[0];
    if (!layer) return undefined;

    const existing = (await folder.getEntries()).map((e) => e.name);
    const name = `${baseName}_${nextIndex(existing, { prefix: `${baseName}_`, extension: ".psb" })}.psb`;

    const path = await modal("Layer to linked file", async () => {
      layer.name = name;
      const file = await folder.createFile(name, { overwrite: false });
      const token = storage.localFileSystem.createSessionToken(file);
      const result = await host.batchPlay([
        { _obj: "newPlacedLayer" },
        {
          _obj: "placedLayerConvertToLinked",
          _target: [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }],
          using: { _path: token, _kind: "local" },
        },
      ]);
      return findNested(result, "_path")?._path;
    });
    return { name, path };
  }

  return { place, placeFitted, convertToSmartObject, convertToLinked, layerToLinkedFile };
}

module.exports = {
  createSmartObjects,
};
