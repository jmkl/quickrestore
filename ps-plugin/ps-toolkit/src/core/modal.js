"use strict";
/**
 * Photoshop requires state-changing work to run inside `core.executeAsModal`.
 * @module core/modal
 */

/**
 * @param {import("./host.js").Host} host
 */
function createModal(host) {
  /**
   * Run `fn` in a modal scope and return its result (the original code threw
   * the result away). Errors are propagated.
   *
   * Calls may be nested (an inner call simply runs inside the outer scope),
   * but concurrent *un-awaited* calls are not supported by Photoshop - always
   * `await` toolkit calls one after another.
   *
   * @template T
   * @param {string} commandName  label shown in the History panel / progress bar
   * @param {(ctx: any, descriptor: any) => Promise<T> | T} fn
   * @param {object} [options]    extra `executeAsModal` options
   * @returns {Promise<T>}
   */
  async function modal(commandName, fn, options = {}) {
    return host.core.executeAsModal(
      async (ctx, descriptor) => fn(ctx, descriptor),
      { commandName: commandName || "Toolkit", ...options },
    );
  }
  return modal;
}

module.exports = {
  createModal,
};
