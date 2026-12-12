"use strict";
/**
 * Document-level operations: create, save.
 * @module photoshop/documents
 */
const { requireStorage } = require("../core/host.js");
const { nextIndex } = require("../core/utils.js");

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createDocuments(host, modal) {
  const { app } = host;

  /**
   * Create a new document from a Photoshop preset.
   * @param {object} [options]
   * @param {string} [options.preset="Thumbnail"]
   * @param {boolean} [options.artboard=false]
   */
  async function create({ preset = "Thumbnail", artboard = false } = {}) {
    await modal("Create document", async () => {
      await host.batchPlay([
        {
          _obj: "make",
          new: {
            _obj: "document",
            artboard,
            autoPromoteBackgroundLayer: false,
            preset,
          },
        },
      ]);
    });
  }

  /**
   * Save the active document as `<name>.psd` and (optionally) a `<name>.jpeg`
   * copy in `folder`.
   *
   * @param {any} folder  UXP folder entry
   * @param {string} name  file name without extension
   * @param {object} [options]
   * @param {boolean} [options.psd=true]
   * @param {boolean} [options.jpeg=true]
   * @param {number} [options.jpegQuality=10]  0-12 (Photoshop scale)
   * @returns {Promise<{psdPath?: string, jpegPath?: string}>} native paths
   */
  async function saveAs(folder, name, { psd = true, jpeg = true, jpegQuality = 10 } = {}) {
    const storage = requireStorage(host);
    const fs = storage.localFileSystem;
    const psdFile = psd ? await folder.createFile(`${name}.psd`, { overwrite: true }) : null;
    const jpegFile = jpeg ? await folder.createFile(`${name}.jpeg`, { overwrite: true }) : null;

    return modal("Save document", async () => {
      const documentID = app.activeDocument.id;
      const steps = [];
      if (psdFile) {
        steps.push({
          _obj: "save",
          as: { _obj: "photoshop35Format", maximizeCompatibility: true },
          in: { _path: fs.createSessionToken(psdFile), _kind: "local" },
          documentID,
          lowerCase: true,
          saveStage: { _enum: "saveStageType", _value: "saveBegin" },
        });
      }
      if (jpegFile) {
        steps.push({
          _obj: "save",
          as: {
            _obj: "JPEG",
            extendedQuality: jpegQuality,
            matteColor: { _enum: "matteColor", _value: "none" },
          },
          in: { _path: fs.createSessionToken(jpegFile), _kind: "local" },
          documentID,
          copy: true,
          lowerCase: true,
          saveStage: { _enum: "saveStageType", _value: "saveBegin" },
        });
      }
      const result = await host.batchPlay(steps);
      const out = {};
      let i = 0;
      if (psdFile) out.psdPath = result[i++]?.in?._path ?? psdFile.nativePath;
      if (jpegFile) out.jpegPath = result[i++]?.in?._path ?? jpegFile.nativePath;
      return out;
    });
  }

  /**
   * Save with automatic numbering:
   * - untitled document -> `<next number>.psd/.jpeg` (1, 2, 3, ...)
   * - document already named `foo.psd` -> overwrites `foo.psd/.jpeg` in `folder`
   * - anything else -> `undefined` (nothing saved)
   *
   * @param {any} folder
   * @param {Parameters<typeof saveAs>[2]} [options]
   * @returns {Promise<{psdPath?: string, jpegPath?: string} | undefined>}
   */
  async function saveNumbered(folder, options) {
    const title = app.activeDocument.title;
    if (title.includes("Untitled")) {
      const names = (await folder.getEntries()).map((e) => e.name);
      const n = Math.max(1, nextIndex(names, { extension: ".psd" }));
      return saveAs(folder, String(n), options);
    }
    if (title.endsWith(".psd")) {
      return saveAs(folder, title.replace(/\.psd$/, ""), options);
    }
    return undefined;
  }

  return { create, saveAs, saveNumbered };
}

module.exports = {
  createDocuments,
};
