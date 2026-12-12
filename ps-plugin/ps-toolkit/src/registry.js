"use strict";
/**
 * Name -> function registry for "call this function by name" use cases such as
 * remote control over a socket. Uses a `Map`, so names like `constructor` or
 * `__proto__` can never resolve to inherited properties (the original used a
 * plain object, which allowed that).
 * @module registry
 */

function createRegistry() {
  /** @type {Map<string, Function>} */
  const fns = new Map();

  const registry = {
    /**
     * @param {string} name
     * @param {Function} fn
     */
    register(name, fn) {
      if (typeof fn !== "function") throw new TypeError(`register("${name}"): not a function`);
      fns.set(name, fn);
      return registry;
    },

    /**
     * Register many at once.
     * @param {Record<string, Function>} map
     */
    registerAll(map) {
      for (const [name, fn] of Object.entries(map)) registry.register(name, fn);
      return registry;
    },

    has: (name) => fns.has(name),
    list: () => [...fns.keys()].sort(),

    /**
     * Call a registered function.
     * @template T
     * @param {string} name
     * @param {unknown[] | unknown} [args]  array of arguments (a single non-array is wrapped)
     * @returns {Promise<T>}
     * @throws {Error} `Unknown function: <name>` for unregistered names
     */
    async call(name, args) {
      const fn = fns.get(name);
      if (!fn) throw new Error(`Unknown function: ${name}`);
      const list = Array.isArray(args) ? args : args === undefined ? [] : [args];
      return fn(...list);
    },
  };
  return registry;
}

/**
 * Flatten a toolkit (or any nested object of functions) into
 * `{ "text.arrange": fn, "align.left": fn, ... }`.
 *
 * @param {Record<string, any>} tree
 * @param {string[]} [skip]  top-level keys to leave out
 * @returns {Record<string, Function>}
 */
function flattenCommands(tree, skip = []) {
  const out = {};
  const walk = (node, path) => {
    for (const [key, value] of Object.entries(node)) {
      if (!path.length && skip.includes(key)) continue;
      const name = [...path, key].join(".");
      if (typeof value === "function") out[name] = value;
      else if (value && typeof value === "object" && !Array.isArray(value)) walk(value, [...path, key]);
    }
  };
  walk(tree, []);
  return out;
}

module.exports = {
  createRegistry,
  flattenCommands,
};
