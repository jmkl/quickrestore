"use strict";
/**
 * Remember user-picked folders across sessions with UXP persistent tokens.
 * Generic replacement for the original `TokenHelper` (no hard-coded sub-folder names).
 * @module storage/folders
 */
const { requireStorage } = require("../core/host.js");

/**
 * Minimal key/value store (a subset of `localStorage`).
 * @typedef {object} KeyValueStore
 * @property {(key: string) => string | null} getItem
 * @property {(key: string, value: string) => void} setItem
 * @property {(key: string) => void} removeItem
 */

/** In-memory fallback for environments without `localStorage`. */
function createMemoryStore() {
  const map = new Map();
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => void map.set(k, String(v)),
    removeItem: (k) => void map.delete(k),
  };
}

/**
 * @param {import("../core/host.js").Host} host
 * @param {object} [options]
 * @param {KeyValueStore} [options.store]  where tokens are saved; defaults to `localStorage`, else memory
 */
function createFolderStore(host, { store } = {}) {
  const storage = requireStorage(host);
  const fs = storage.localFileSystem;
  const kv = store ?? (typeof localStorage !== "undefined" ? localStorage : createMemoryStore());

  /** @type {Map<string, any>} */
  const cache = new Map();

  /** Resolve a folder from its saved token, or `null`. */
  async function restore(key) {
    const token = kv.getItem(key);
    if (!token) return null;
    try {
      const entry = await fs.getEntryForPersistentToken(token);
      return entry?.isFolder ? entry : null;
    } catch {
      kv.removeItem(key); // stale token
      return null;
    }
  }

  /** Show the folder picker; `null` if the user cancels. */
  async function pick() {
    try {
      return (await fs.getFolder({ initialDomain: storage.domains?.userDocuments })) || null;
    } catch {
      return null;
    }
  }

  /**
   * Get the folder remembered under `key`. If none is saved, ask the user to pick one.
   *
   * @param {string} key  storage key, e.g. "project-root"
   * @param {object} [options]
   * @param {boolean} [options.prompt=true]  ask the user when nothing is saved
   * @returns {Promise<any | null>}
   */
  async function get(key, { prompt = true } = {}) {
    if (cache.has(key)) return cache.get(key);
    let folder = await restore(key);
    if (!folder && prompt) {
      folder = await pick();
      if (folder) kv.setItem(key, await fs.createPersistentToken(folder));
    }
    if (folder) cache.set(key, folder);
    return folder;
  }

  /**
   * Always ask the user and overwrite the saved folder.
   * @param {string} key
   */
  async function choose(key) {
    const folder = await pick();
    if (!folder) return null;
    kv.setItem(key, await fs.createPersistentToken(folder));
    cache.set(key, folder);
    return folder;
  }

  /** Forget one saved folder (or all when `key` is omitted). */
  function forget(key) {
    if (key) {
      kv.removeItem(key);
      cache.delete(key);
    } else {
      for (const k of cache.keys()) kv.removeItem(k);
      cache.clear();
    }
  }

  /**
   * Resolve `names` below a stored folder: `child("root", "ComfyUI", "input")`.
   * @param {string} key
   * @param {...string} names
   * @returns {Promise<any | null>} the entry, or `null` if any step is missing
   */
  async function child(key, ...names) {
    let entry = await get(key);
    for (const name of names) {
      if (!entry) return null;
      try {
        entry = await entry.getEntry(name);
      } catch {
        return null;
      }
    }
    return entry;
  }

  /**
   * One-shot read/write helpers for entries.
   * @param {any} entry
   * @returns {string} session token usable in batchPlay `_path`
   */
  function sessionToken(entry) {
    return fs.createSessionToken(entry);
  }

  return { get, choose, forget, child, sessionToken };
}

module.exports = {
  createMemoryStore,
  createFolderStore,
};
