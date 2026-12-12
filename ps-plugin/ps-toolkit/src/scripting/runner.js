"use strict";
/**
 * Run user-supplied JavaScript with access to Photoshop through an
 * interpreter. Bring your own interpreter (the original used `sval`), so this
 * package has no hard dependency on it.
 *
 * SECURITY: scripts get full access to whatever you put in `globals`
 * (file system, Photoshop, ...). Only run scripts from sources you trust.
 * @module scripting/runner
 */

let counter = 0;

/**
 * @typedef {object} ScriptResult
 * @property {boolean} ok
 * @property {any} [data]    return value of the script when `ok`
 * @property {Error} [error] when not `ok`
 */

/**
 * @param {object} options
 * @param {new (options?: object) => {import(globals: object): void, run(code: string): any, exports: any}} options.Sval
 *   the `sval` class (`import Sval from "sval"`) or any compatible interpreter
 * @param {Record<string, any>} [options.globals]  names made available to scripts
 * @param {number} [options.ecmaVer=9]
 * @param {boolean} [options.sandBox=false]
 */
function createScriptRunner({ Sval, globals = {}, ecmaVer = 9, sandBox = false }) {
  if (!Sval) throw new TypeError("createScriptRunner: pass the Sval class");
  const interpreter = new Sval({ ecmaVer, sandBox });
  interpreter.import(globals);

  return {
    /** Make more names available to later scripts. */
    addGlobals(extra) {
      interpreter.import(extra);
    },

    /**
     * Evaluate helper source once (functions defined here are visible to later scripts).
     * @param {string} source
     */
    loadHelpers(source) {
      interpreter.run(source);
    },

    /**
     * Run a script body. It is wrapped in an `async function`, so you can use
     * `await` and `return` a value.
     *
     * Never rejects: errors are returned as `{ ok: false, error }`.
     *
     * @param {string} source
     * @returns {Promise<ScriptResult>}
     */
    async run(source) {
      const key = `__result_${++counter}`;
      try {
        interpreter.run(`
          "use strict";
          async function userCode(){${source}\n};
          exports.${key} = userCode();
        `);
        const data = await interpreter.exports[key];
        delete interpreter.exports[key];
        return { ok: true, data };
      } catch (error) {
        return { ok: false, error: error instanceof Error ? error : new Error(String(error)) };
      }
    },
  };
}

module.exports = {
  createScriptRunner,
};
