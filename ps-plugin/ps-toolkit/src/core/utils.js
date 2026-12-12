"use strict";
/**
 * Small, dependency-free helpers. Everything here is pure JavaScript and runs
 * in Node, browsers and UXP.
 * @module core/utils
 */

/**
 * Short random identifier (letters + digits), e.g. `"k3j9x0a1b2cd"`.
 * Not cryptographically secure - use it for file / layer names only.
 * @param {number} [length=12]
 * @returns {string}
 */
function randomName(length = 12) {
  let out = "";
  while (out.length < length) out += Math.random().toString(36).slice(2);
  return out.slice(0, length);
}

/**
 * Linearly re-scale `value` from `[0, fromMax]` to `[0, toMax]` and round.
 * `mapRange(360, 720, 4096) === 2048`
 * @param {number} value
 * @param {number} fromMax
 * @param {number} toMax
 * @returns {number}
 */
function mapRange(value, fromMax, toMax) {
  return Math.round((value / fromMax) * toMax);
}

/**
 * Convert `#rgb` / `#rrggbb` (with or without `#`) to `[r, g, b]` (0-255).
 * @param {string} hex
 * @returns {[number, number, number]}
 * @throws {TypeError} if the string is not a valid hex colour
 */
function hexToRgb(hex) {
  const cleaned = String(hex).trim().replace(/^#/, "");
  if (!/^([0-9a-f]{3}|[0-9a-f]{6})$/i.test(cleaned)) {
    throw new TypeError(`hexToRgb: invalid hex colour "${hex}"`);
  }
  const full =
    cleaned.length === 3
      ? cleaned
          .split("")
          .map((c) => c + c)
          .join("")
      : cleaned;
  return [
    parseInt(full.slice(0, 2), 16),
    parseInt(full.slice(2, 4), 16),
    parseInt(full.slice(4, 6), 16),
  ];
}

/**
 * @param {number} ms
 * @returns {Promise<void>}
 */
function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * Reject if `promise` does not settle within `ms`.
 * @template T
 * @param {Promise<T>} promise
 * @param {number} ms
 * @param {string} [label]
 * @returns {Promise<T>}
 */
function withTimeout(promise, ms, label = "operation") {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(
      () => reject(new Error(`${label} timed out after ${ms}ms`)),
      ms,
    );
  });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

/**
 * Run `fn`; on error call `onError` (if given) and return its value,
 * otherwise return `undefined`.
 * @template T
 * @param {() => T} fn
 * @param {(error: any) => T} [onError]
 * @returns {T | undefined}
 */
function tryCatch(fn, onError) {
  try {
    return fn();
  } catch (error) {
    return onError ? onError(error) : undefined;
  }
}

/**
 * Async version of {@link tryCatch}.
 * @template T
 * @param {() => Promise<T>} fn
 * @param {(error: any) => (T | Promise<T>)} [onError]
 * @returns {Promise<T | undefined>}
 */
async function tryCatchAsync(fn, onError) {
  try {
    return await fn();
  } catch (error) {
    return onError ? await onError(error) : undefined;
  }
}

const B64 =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/**
 * Encode bytes as base64. Uses `btoa` / `Buffer` when available and falls back
 * to a pure-JS encoder, so it works in every runtime.
 * @param {ArrayBuffer | Uint8Array} data
 * @returns {string}
 */
function bytesToBase64(data) {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  if (typeof Buffer !== "undefined") return Buffer.from(bytes).toString("base64");
  let out = "";
  for (let i = 0; i < bytes.length; i += 3) {
    const b0 = bytes[i];
    const b1 = bytes[i + 1];
    const b2 = bytes[i + 2];
    out += B64[b0 >> 2];
    out += B64[((b0 & 3) << 4) | ((b1 ?? 0) >> 4)];
    out += b1 === undefined ? "=" : B64[((b1 & 15) << 2) | ((b2 ?? 0) >> 6)];
    out += b2 === undefined ? "=" : B64[b2 & 63];
  }
  return out;
}

/**
 * Next integer for names like `name_0.psb`, `name_1.psb`, ... (or `1.psd`, `2.psd`).
 * Returns `0` when nothing matches.
 *
 * @param {string[]} names existing file names
 * @param {object} [opts]
 * @param {string} [opts.extension]  only consider names ending with this (e.g. ".psb")
 * @param {string} [opts.prefix]     only consider names starting with this (e.g. "hero_")
 * @returns {number} the next free index
 */
function nextIndex(names, { extension = "", prefix = "" } = {}) {
  let max = -1;
  for (const name of names) {
    if (extension && !name.endsWith(extension)) continue;
    if (prefix && !name.startsWith(prefix)) continue;
    const stem = name.slice(prefix.length, name.length - extension.length);
    const match = stem.match(/(\d+)$/);
    if (match) max = Math.max(max, parseInt(match[1], 10));
  }
  return max + 1;
}

/**
 * Find the first nested object that has own property `key`.
 * Used to dig `_path` out of batchPlay results.
 * @param {any} root
 * @param {string} key
 * @returns {any}
 */
function findNested(root, key) {
  const seen = new Set();
  const stack = [root];
  while (stack.length) {
    const node = stack.pop();
    if (!node || typeof node !== "object" || seen.has(node)) continue;
    seen.add(node);
    if (Object.prototype.hasOwnProperty.call(node, key) && node[key]) return node;
    for (const value of Object.values(node)) stack.push(value);
  }
  return undefined;
}

module.exports = {
  randomName,
  mapRange,
  hexToRgb,
  sleep,
  withTimeout,
  tryCatch,
  tryCatchAsync,
  bytesToBase64,
  nextIndex,
  findNested,
};
