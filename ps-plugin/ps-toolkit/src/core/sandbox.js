"use strict";
/**
 * Run strings / functions and capture the outcome instead of throwing.
 *
 * SECURITY: string execution uses `new Function`. It is NOT a security
 * boundary - only run code you trust. The timeout also cannot interrupt
 * synchronous infinite loops; it only stops waiting for the result.
 * @module core/sandbox
 */

/**
 * @template T
 * @typedef {object} SandboxResult
 * @property {boolean} success
 * @property {T} [result]
 * @property {{name: string, message: string, stack?: string}} [error]
 * @property {number} executionTime  milliseconds
 */

/**
 * @typedef {object} SandboxOptions
 * @property {number} [timeout=5000]
 * @property {boolean} [allowAsync=false]  wrap string code in an async function (enables `await`)
 * @property {Record<string, any>} [context]  variables injected into string code
 */

const now = () =>
  typeof performance !== "undefined" ? performance.now() : Date.now();

function describe(error) {
  return {
    name: error instanceof Error ? error.name : "Error",
    message: error instanceof Error ? error.message : String(error),
    stack: error instanceof Error ? error.stack : undefined,
  };
}

function runString(code, context, allowAsync) {
  const keys = Object.keys(context);
  const values = Object.values(context);
  const body = allowAsync
    ? `return (async () => { ${code} })()`
    : `return (() => { ${code} })()`;
  return new Function(...keys, body)(...values);
}

/**
 * Execute a function or string asynchronously.
 * @template T
 * @param {string | (() => T | Promise<T>)} code
 * @param {SandboxOptions} [options]
 * @returns {Promise<SandboxResult<T>>}
 */
function sandbox(code, options = {}) {
  const { timeout = 5000, allowAsync = false, context = {} } = options;
  const start = now();
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      resolve({
        success: false,
        error: {
          name: "TimeoutError",
          message: `Execution exceeded ${timeout}ms timeout`,
        },
        executionTime: now() - start,
      });
    }, timeout);

    (async () => {
      try {
        const result =
          typeof code === "function"
            ? await code()
            : await runString(code, context, allowAsync);
        clearTimeout(timer);
        resolve({ success: true, result, executionTime: now() - start });
      } catch (error) {
        clearTimeout(timer);
        resolve({ success: false, error: describe(error), executionTime: now() - start });
      }
    })();
  });
}

/**
 * Synchronous variant of {@link sandbox}.
 * @template T
 * @param {string | (() => T)} code
 * @param {Omit<SandboxOptions, "allowAsync">} [options]
 * @returns {SandboxResult<T>}
 */
function sandboxSync(code, options = {}) {
  const { context = {} } = options;
  const start = now();
  try {
    const result =
      typeof code === "function" ? code() : runString(code, context, false);
    return { success: true, result, executionTime: now() - start };
  } catch (error) {
    return { success: false, error: describe(error), executionTime: now() - start };
  }
}

/**
 * Evaluate and return `fallback` on any error.
 * @template T
 * @param {string | (() => T)} code
 * @param {T} fallback
 * @param {Record<string, any>} [context]
 * @returns {T}
 */
function safeEval(code, fallback, context) {
  const out = sandboxSync(code, { context });
  return out.success ? out.result : fallback;
}

module.exports = {
  sandbox,
  sandboxSync,
  safeEval,
};
