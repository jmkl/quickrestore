"use strict";
/**
 * Minimal event emitter. Deliberately NOT based on EventTarget / CustomEvent so
 * it behaves identically in Node, browsers and UXP.
 * @module core/emitter
 */

class Emitter {
  /** @type {Map<string, Set<Function>>} */
  #listeners = new Map();

  /**
   * Subscribe. Returns an unsubscribe function.
   * @param {string} event
   * @param {(payload?: any) => void} listener
   * @returns {() => void}
   */
  on(event, listener) {
    let set = this.#listeners.get(event);
    if (!set) this.#listeners.set(event, (set = new Set()));
    set.add(listener);
    return () => this.off(event, listener);
  }

  /**
   * Subscribe for a single event.
   * @param {string} event
   * @param {(payload?: any) => void} listener
   * @returns {() => void}
   */
  once(event, listener) {
    const off = this.on(event, (payload) => {
      off();
      listener(payload);
    });
    return off;
  }

  /**
   * @param {string} event
   * @param {Function} listener
   */
  off(event, listener) {
    this.#listeners.get(event)?.delete(listener);
  }

  /**
   * Call every listener; a throwing listener never stops the others.
   * @param {string} event
   * @param {any} [payload]
   */
  emit(event, payload) {
    for (const listener of [...(this.#listeners.get(event) ?? [])]) {
      try {
        listener(payload);
      } catch (error) {
        console.error(`[emitter] listener for "${event}" threw`, error);
      }
    }
  }

  removeAllListeners(event) {
    if (event) this.#listeners.delete(event);
    else this.#listeners.clear();
  }
}

module.exports = {
  Emitter,
};
