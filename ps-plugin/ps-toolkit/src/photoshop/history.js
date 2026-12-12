"use strict";
/**
 * History helpers.
 * @module photoshop/history
 */

/**
 * @param {import("../core/host.js").Host} host
 * @param {ReturnType<typeof import("../core/modal.js").createModal>} modal
 */
function createHistory(host, modal) {
  return {
    /**
     * Step back one history state ("Edit > Undo").
     * @returns {Promise<void>}
     */
    async undo() {
      await modal("Undo", async () => {
        await host.batchPlay([
          {
            _obj: "select",
            _target: [
              { _ref: "historyState", _enum: "ordinal", _value: "previous" },
            ],
          },
        ]);
      });
    },

    /**
     * Run `fn` and collapse everything it does into ONE history state.
     * Must be called from inside a modal scope: pass the `ctx` you received
     * from `ps.modal(...)`.
     *
     * @template T
     * @param {any} ctx   modal context (`ctx.hostControl`)
     * @param {string} name  history entry name
     * @param {() => Promise<T>} fn
     * @returns {Promise<T>}
     */
    async suspend(ctx, name, fn) {
      const documentID = host.app.activeDocument.id;
      const token = await ctx.hostControl.suspendHistory({ documentID, name });
      try {
        return await fn();
      } finally {
        await ctx.hostControl.resumeHistory(token, true);
      }
    },
  };
}

module.exports = {
  createHistory,
};
