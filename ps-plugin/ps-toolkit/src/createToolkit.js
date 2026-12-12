"use strict";
/**
 * Composition root: wires every module to one Photoshop host.
 * @module createToolkit
 */
const { createHost } = require("./core/host.js");
const { createModal } = require("./core/modal.js");
const { createLogger, LogLevel } = require("./core/logger.js");
const { createHistory } = require("./photoshop/history.js");
const { createLayers } = require("./photoshop/layers.js");
const { createSelection } = require("./photoshop/selection.js");
const { createAdjustments } = require("./photoshop/adjustments.js");
const { createAlign } = require("./photoshop/align.js");
const { createSmartObjects } = require("./photoshop/smartObjects.js");
const { createDocuments } = require("./photoshop/documents.js");
const { createCameraRaw } = require("./photoshop/cameraRaw.js");
const { createGradient } = require("./photoshop/gradient.js");
const { createText } = require("./photoshop/text.js");
const { createTemplates } = require("./photoshop/templates.js");
const { createImaging } = require("./photoshop/imaging.js");
const { createFolderStore } = require("./storage/folders.js");
const { createRegistry, flattenCommands } = require("./registry.js");

/**
 * Create the toolkit.
 *
 * @example
 * // inside a UXP plugin
 * const ps = createToolkit({
 *   photoshop: require("photoshop"),
 *   uxp: require("uxp"),
 * });
 * await ps.align.left();
 *
 * @param {object} modules
 * @param {any} modules.photoshop  `require("photoshop")` (required)
 * @param {any} [modules.uxp]      `require("uxp")` (needed for files / folders / smart objects / export)
 * @param {object} [modules.logger] object with debug/info/warn/error; defaults to a console logger
 * @param {object} [modules.folderStore] options for `createFolderStore` (e.g. `{ store }`)
 */
function createToolkit({ photoshop, uxp, logger, folderStore } = {}) {
  const host = createHost({ photoshop, uxp });
  const log = logger ?? createLogger({ level: LogLevel.WARN });
  const modal = createModal(host);

  const history = createHistory(host, modal);
  const layers = createLayers(host, modal);
  const selection = createSelection(host, modal);
  const adjustments = createAdjustments(host, modal);
  const align = createAlign(host, modal);
  const smartObjects = createSmartObjects(host, modal);
  const documents = createDocuments(host, modal);
  const cameraRaw = createCameraRaw(host, modal);
  const gradient = createGradient(host, modal, layers);
  const text = createText(host, modal, layers, align);
  const templates = createTemplates(host, modal, layers, smartObjects, text);
  const imaging = createImaging(host, modal, history);

  const toolkit = {
    /** Raw Photoshop handles (`app`, `action`, `core`, ...). */
    host,
    logger: log,
    /** Run a function in `executeAsModal`. */
    modal,
    history,
    layers,
    selection,
    adjustments,
    align,
    smartObjects,
    documents,
    cameraRaw,
    gradient,
    text,
    templates,
    imaging,
    /** Persistent folder picker (needs `uxp`). Created lazily. */
    get folders() {
      return (toolkit._folders ??= createFolderStore(host, folderStore));
    },
    /**
     * Flat `{ "layers.findByName": fn, ... }` map of every operation, handy for
     * remote control (see `createRegistry`).
     * @returns {Record<string, Function>}
     */
    commands() {
      return flattenCommands(
        { history, layers, selection, adjustments, align, smartObjects, documents, cameraRaw, gradient, text, templates, imaging },
      );
    },
    /**
     * Registry pre-filled with {@link commands}.
     * @returns {ReturnType<typeof createRegistry>}
     */
    createRegistry() {
      return createRegistry().registerAll(toolkit.commands());
    },
  };
  return toolkit;
}

module.exports = {
  createToolkit,
};
