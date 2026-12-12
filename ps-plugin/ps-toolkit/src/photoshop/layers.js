"use strict";
/**
 * Layer queries, selection, visibility and geometry.
 * @module photoshop/layers
 */

/**
 * @typedef {object} Bounds
 * @property {number} top
 * @property {number} left
 * @property {number} bottom
 * @property {number} right
 */

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createLayers(host, modal) {
  const { app } = host;

  /**
   * Fast bulk read of layer properties via the `multiGet` descriptor.
   * Every row always contains `name` and `layerID`.
   *
   * @param {string[]} [props]  extra properties, e.g. `["boundsNoEffects", "textKey"]`
   * @returns {Promise<any[]>} raw batchPlay result (`result[0].list` holds the rows)
   */
  async function multiGet(props = []) {
    return host.batchPlay([
      {
        _obj: "multiGet",
        _target: { _ref: "document", _id: app.activeDocument.id },
        extendedReference: [
          ["name", "layerID", ...props],
          { _obj: "layer", index: 1, count: -1 },
        ],
      },
    ]);
  }

  /**
   * Same as {@link multiGet} but returns just the rows.
   * @param {string[]} [props]
   * @returns {Promise<any[]>}
   */
  async function list(props = []) {
    const result = await multiGet(props);
    return result?.[0]?.list ?? [];
  }

  /**
   * Recursively find all layers with an exact name.
   * @param {string} name
   * @param {Iterable<any>} [root]  defaults to the active document's layers
   * @returns {any[]} DOM Layer objects
   */
  function findByName(name, root = app.activeDocument.layers) {
    const found = [];
    for (const layer of root) {
      if (layer.name === name) found.push(layer);
      if (layer.kind === "group" && layer.layers) {
        found.push(...findByName(name, layer.layers));
      }
    }
    return found;
  }

  /** @returns {any | undefined} first active layer */
  function getActive() {
    return app.activeDocument.activeLayers[0];
  }

  /**
   * Make one layer the active selection.
   * @param {number} id
   */
  async function selectById(id) {
    await modal("Select layer", async () => {
      await host.batchPlay([
        { _obj: "select", _target: [{ _ref: "layer", _id: id }] },
      ]);
    });
  }

  /**
   * Select several layers at once.
   * @param {number[]} ids
   */
  async function selectByIds(ids) {
    await modal("Select layers", async () => {
      await host.batchPlay([
        {
          _obj: "select",
          _target: ids.map((id) => ({ _ref: "layer", _id: id })),
        },
      ]);
    });
  }

  /** Deselect all layers. */
  async function deselectAll() {
    await modal("Deselect", async () => {
      await host.batchPlay([
        {
          _obj: "selectNoLayers",
          _target: [{ _ref: "layer", _enum: "ordinal", _value: "targetEnum" }],
        },
      ]);
    });
  }

  /**
   * Show or hide layers by name, optionally also their layer effects.
   *
   * Replaces the hard-coded `toggleLayer()` of the original plugin: you now
   * pass the names yourself.
   *
   * @param {string[]} names           layers to show/hide
   * @param {boolean} visible
   * @param {object} [options]
   * @param {string[]} [options.effectsOf=[]]  layers whose *effects* are shown/hidden too
   */
  async function setVisibility(names, visible, { effectsOf = [] } = {}) {
    const verb = visible ? "show" : "hide";
    for (const name of names) {
      await modal(`${verb} ${name}`, async () => {
        await host.batchPlay([
          { _obj: verb, null: [{ _ref: "layer", _name: name }] },
          ...effectsOf.map((layerName) => ({
            _obj: verb,
            null: [
              { _ref: [{ _ref: "layerEffects" }, { _ref: "layer", _name: layerName }] },
            ],
          })),
        ]);
      });
    }
  }

  /**
   * Combined bounds of layers (uses `boundsNoEffects`).
   * @param {any[]} [layers]  defaults to the active layers
   * @returns {Bounds & {width: number, height: number, widest: any | null}}
   */
  function getCombinedBounds(layers = app.activeDocument.activeLayers) {
    let top = Infinity;
    let left = Infinity;
    let bottom = -Infinity;
    let right = -Infinity;
    let widest = null;
    let maxWidth = -Infinity;
    for (const layer of layers) {
      const b = layer.boundsNoEffects;
      top = Math.min(top, b.top);
      left = Math.min(left, b.left);
      bottom = Math.max(bottom, b.bottom);
      right = Math.max(right, b.right);
      const width = b.right - b.left;
      if (width > maxWidth) {
        maxWidth = width;
        widest = layer;
      }
    }
    return { top, left, bottom, right, width: right - left, height: bottom - top, widest };
  }

  /**
   * Move a layer so its top-left (no effects) lands on `(left, top)`.
   * @param {any} layer
   * @param {number} left
   * @param {number} top
   */
  async function moveTo(layer, left, top) {
    await modal("Move layer", async () => {
      const b = layer.boundsNoEffects;
      await layer.translate(left - b.left, top - b.top);
    });
  }

  /**
   * Scale a layer uniformly by percentage around its centre.
   * @param {any} layer
   * @param {number} percent  100 = unchanged
   */
  async function scale(layer, percent) {
    await modal("Scale layer", async () => {
      await layer.scale(percent, percent, host.constants.AnchorPosition.MIDDLECENTER);
    });
  }

  /**
   * @param {any} layer
   * @param {string} name
   */
  async function rename(layer, name) {
    await modal("Rename layer", async () => {
      layer.name = name;
    });
  }

  /** @param {any} layer */
  async function remove(layer) {
    await modal("Delete layer", async () => {
      layer.delete();
    });
  }

  /**
   * @param {any} layer
   * @returns {Promise<any>} the duplicate
   */
  async function duplicate(layer) {
    return modal("Duplicate layer", async () => layer.duplicate());
  }

  return {
    multiGet,
    list,
    findByName,
    getActive,
    selectById,
    selectByIds,
    deselectAll,
    setVisibility,
    getCombinedBounds,
    moveTo,
    scale,
    rename,
    remove,
    duplicate,
  };
}

module.exports = {
  createLayers,
};
