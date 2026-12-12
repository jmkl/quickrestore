"use strict";
/**
 * Host wiring. The library never imports `photoshop` or `uxp` itself - you hand
 * them in. That keeps the package bundler-agnostic and lets you test with mocks.
 * @module core/host
 */

/**
 * @typedef {object} Host
 * @property {any} app           `require("photoshop").app`
 * @property {any} action        `require("photoshop").action`
 * @property {any} core          `require("photoshop").core`
 * @property {any} constants     `require("photoshop").constants`
 * @property {any} [storage]     `require("uxp").storage`
 * @property {any} [fs]          `storage.localFileSystem`
 * @property {any} [formats]     `storage.formats`
 * @property {(descriptors: object[], options?: object) => Promise<any[]>} batchPlay
 */

/**
 * @param {object} modules
 * @param {any} modules.photoshop  the `photoshop` module
 * @param {any} [modules.uxp]      the `uxp` module (needed for file-based features)
 * @returns {Host}
 */
function createHost({ photoshop, uxp } = {}) {
  if (!photoshop || !photoshop.app || !photoshop.action || !photoshop.core) {
    throw new TypeError(
      'createHost: pass the Photoshop module, e.g. createToolkit({ photoshop: require("photoshop") })',
    );
  }
  const { app, action, core, constants } = photoshop;
  const storage = uxp?.storage;
  return Object.freeze({
    app,
    action,
    core,
    constants,
    storage,
    fs: storage?.localFileSystem,
    formats: storage?.formats,
    batchPlay: (descriptors, options = {}) =>
      action.batchPlay(descriptors, options),
  });
}

/**
 * @param {Host} host
 * @returns {any} the uxp storage module
 * @throws if `uxp` was not provided
 */
function requireStorage(host) {
  if (!host.storage) {
    throw new Error(
      'This feature needs the UXP module: createToolkit({ photoshop, uxp: require("uxp") })',
    );
  }
  return host.storage;
}

module.exports = {
  createHost,
  requireStorage,
};
