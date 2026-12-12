"use strict";
/**
 * Tiny levelled logger with pluggable sinks. Replaces the original DOM-bound
 * logger so the library has no dependency on `document`.
 * @module core/logger
 */

const LogLevel = Object.freeze({
  DEBUG: 10,
  INFO: 20,
  SUCCESS: 25,
  WARN: 30,
  ERROR: 40,
  SILENT: 100,
});

/**
 * @typedef {object} LogEntry
 * @property {string} level  "debug" | "info" | "success" | "warn" | "error"
 * @property {string} tag
 * @property {any} content
 * @property {Date} time
 */

/** Sink that writes to `console`. */
const consoleSink = (entry) => {
  const fn =
    entry.level === "error"
      ? console.error
      : entry.level === "warn"
        ? console.warn
        : console.log;
  fn(`[${entry.tag}]`, entry.content);
};

/**
 * Sink that appends rows to a DOM element (optional, browser/UXP only).
 * @param {object} opts
 * @param {HTMLElement} opts.element  container to append into
 * @param {number} [opts.maxEntries=50]
 * @returns {(entry: LogEntry) => void}
 */
function domSink({ element, maxEntries = 50 }) {
  return (entry) => {
    const row = element.ownerDocument.createElement("div");
    row.className = `log-entry ${entry.level}`;
    const text =
      typeof entry.content === "object"
        ? safeStringify(entry.content)
        : String(entry.content);
    row.textContent = `${entry.time.toLocaleTimeString()} [${entry.tag}] ${text}`;
    element.appendChild(row);
    while (element.childElementCount > maxEntries) {
      element.removeChild(element.firstElementChild);
    }
    element.scrollTop = element.scrollHeight;
  };
}

function safeStringify(value) {
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

/**
 * @param {object} [options]
 * @param {number} [options.level=LogLevel.INFO]  minimum level that is emitted
 * @param {Array<(entry: LogEntry) => void>} [options.sinks]  defaults to `[consoleSink]`
 */
function createLogger({ level = LogLevel.INFO, sinks = [consoleSink] } = {}) {
  const state = { level, sinks: [...sinks] };

  const write = (name, value) => (tag, content) => {
    if (value < state.level) return;
    const entry = { level: name, tag, content, time: new Date() };
    for (const sink of state.sinks) {
      try {
        sink(entry);
      } catch {
        /* a broken sink must never break the caller */
      }
    }
  };

  return {
    debug: write("debug", LogLevel.DEBUG),
    info: write("info", LogLevel.INFO),
    success: write("success", LogLevel.SUCCESS),
    warn: write("warn", LogLevel.WARN),
    error: write("error", LogLevel.ERROR),
    /** @param {number} next one of {@link LogLevel} */
    setLevel(next) {
      state.level = next;
    },
    /** @param {(entry: LogEntry) => void} sink */
    addSink(sink) {
      state.sinks.push(sink);
    },
  };
}

/** Logger that discards everything. */
const silentLogger = createLogger({ level: LogLevel.SILENT, sinks: [] });

module.exports = {
  LogLevel,
  consoleSink,
  domSink,
  createLogger,
  silentLogger,
};
