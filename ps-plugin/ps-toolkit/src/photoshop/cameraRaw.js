"use strict";
/**
 * Camera Raw (and other) smart filters on the active layer.
 * @module photoshop/cameraRaw
 */

const CAMERA_RAW_FILTER = "Adobe Camera Raw Filter";

/**
 * @typedef {object} CameraRawSettings
 * @property {number} [temp=0]
 * @property {number} [tint=0]
 * @property {number} [texture=0]
 * @property {number} [clarity=0]
 * @property {number} [dehaze=0]
 * @property {number} [sharpen=0]
 * @property {number} [sharpenRadius=1]
 * @property {number} [sharpenDetail=25]
 * @property {number} [noiseReduction=0]
 * @property {number} [noiseReductionDetail=50]
 */

/** @type {Required<CameraRawSettings>} */
const DEFAULT_CAMERA_RAW = Object.freeze({
  temp: 0,
  tint: 0,
  texture: 0,
  clarity: 0,
  dehaze: 0,
  sharpen: 0,
  sharpenRadius: 1,
  sharpenDetail: 25,
  noiseReduction: 0,
  noiseReductionDetail: 50,
});

/**
 * Build the batchPlay descriptor for the Camera Raw filter.
 * Pure function - safe to unit-test without Photoshop.
 * @param {CameraRawSettings} settings
 * @returns {object}
 */
function buildCameraRawDescriptor(settings = {}) {
  const s = { ...DEFAULT_CAMERA_RAW, ...settings };
  return {
    _obj: CAMERA_RAW_FILTER,
    $CrVe: "16.4",
    $PrVN: 6,
    $PrVe: 251920384,
    $WBal: { _enum: "$WBal", _value: "customEnum" },
    $Temp: s.temp,
    $Tint: s.tint,
    $CrTx: s.texture,
    $Cl12: s.clarity,
    $Dhze: s.dehaze,
    sharpen: s.sharpen,
    $ShpR: s.sharpenRadius,
    $ShpD: s.sharpenDetail,
    $ShpM: 0,
    $LNR: s.noiseReduction,
    $LNRD: s.noiseReductionDetail,
    $LNRC: 0,
    $TMMs: 0,
    $PGTM: 0,
    RGBSetupClass: 0,
    _isCommand: true,
  };
}

/**
 * Inverse of {@link buildCameraRawDescriptor}: read settings out of a filter descriptor.
 * @param {any} filter
 * @returns {Required<CameraRawSettings>}
 */
function parseCameraRawDescriptor(filter) {
  return {
    temp: filter.$Temp,
    tint: filter.$Tint,
    texture: filter.$CrTx,
    clarity: filter.$Cl12,
    dehaze: filter.$Dhze,
    sharpen: filter.sharpen,
    sharpenRadius: filter.$ShpR,
    sharpenDetail: filter.$ShpD,
    noiseReduction: filter.$LNR,
    noiseReductionDetail: filter.$LNRD,
  };
}

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createCameraRaw(host, modal) {
  const { app } = host;

  /** Smart filters currently on the active layer. */
  async function getFilters() {
    const layer = app.activeDocument.activeLayers[0];
    if (!layer) return [];
    const [data] = await host.batchPlay([
      {
        _obj: "get",
        _target: [
          { _ref: "layer", _id: layer.id },
          { _ref: "document", _id: app.activeDocument.id },
        ],
      },
    ]);
    return data?.smartObject?.filterFX ?? [];
  }

  function buildFilterFX(index, filter, blendOverlay) {
    const set = {
      _obj: "set",
      _target: [
        { _ref: "filterFX", _index: index + 1 },
        { _ref: "layer", _enum: "ordinal", _value: "targetEnum" },
      ],
      filterFX: { _obj: "filterFX", filter },
    };
    if (blendOverlay) {
      set.filterFX.blendOptions = {
        _obj: "blendOptions",
        opacity: { _unit: "percentUnit", _value: 100 },
        mode: { _enum: "blendMode", _value: "overlay" },
      };
    }
    return set;
  }

  /**
   * Apply (or update, if it already exists) any smart filter on the active layer.
   * The layer is converted to a smart object first when needed.
   *
   * @param {object} descriptor  filter descriptor (e.g. from {@link buildCameraRawDescriptor})
   * @param {string} [filterObject=descriptor._obj]  `_obj` name used to detect an existing filter
   * @throws re-throws Photoshop errors (the original swallowed them)
   */
  async function applyFilter(descriptor, filterObject = descriptor._obj) {
    const isHighPass = filterObject === "highPass";
    await modal("Smart filter", async () => {
      const findIndex = (filters) =>
        filters.findIndex((f) => f.filter?._obj === filterObject);

      const before = await getFilters();
      const index = findIndex(before);

      const layer = app.activeDocument.activeLayers[0];
      if (layer && layer.kind !== "smartObject") {
        await host.batchPlay([{ _obj: "newPlacedLayer" }]);
      }

      if (index > -1) {
        await host.batchPlay([buildFilterFX(index, descriptor, isHighPass)]);
        return;
      }
      await host.batchPlay([descriptor]);
      if (isHighPass) {
        const after = await getFilters();
        const i = findIndex(after);
        if (i > -1) await host.batchPlay([buildFilterFX(i, descriptor, true)]);
      }
    });
  }

  /**
   * Apply Camera Raw settings to the active layer (creates a smart object if needed).
   * @param {CameraRawSettings} settings
   */
  async function apply(settings) {
    await applyFilter(buildCameraRawDescriptor(settings), CAMERA_RAW_FILTER);
  }

  /**
   * Read the Camera Raw settings currently on the active layer.
   * @returns {Promise<{applied: boolean, settings: Required<CameraRawSettings>}>}
   *   `settings` falls back to {@link DEFAULT_CAMERA_RAW} when nothing is applied.
   */
  async function read() {
    const filters = await getFilters();
    const raw = filters.find((f) => f.filter?._obj === CAMERA_RAW_FILTER);
    return raw
      ? { applied: true, settings: parseCameraRawDescriptor(raw.filter) }
      : { applied: false, settings: { ...DEFAULT_CAMERA_RAW } };
  }

  return { apply, read, applyFilter, getFilters };
}

module.exports = {
  CAMERA_RAW_FILTER,
  DEFAULT_CAMERA_RAW,
  buildCameraRawDescriptor,
  parseCameraRawDescriptor,
  createCameraRaw,
};
