"use strict";
/**
 * WebSocket client with automatic reconnect and JSON messages.
 * @module network/socket
 */
const { Emitter } = require("../core/emitter.js");

const OPEN = 1; // WebSocket.OPEN

/**
 * Events: `open`, `close`, `error`, `message` (parsed JSON), `reconnecting` ({ in: ms }).
 *
 * @example
 * const socket = new ReconnectingSocket({ url: "ws://127.0.0.1:1818" });
 * socket.on("message", (msg) => console.log(msg));
 * socket.send({ type: "ping" });
 */
class ReconnectingSocket extends Emitter {
  #socket = null;
  #timer = null;
  #closedByUser = false;
  #options;

  /**
   * @param {object} options
   * @param {string} options.url
   * @param {number} [options.reconnectDelay=3000]  ms; `0` disables reconnecting
   * @param {boolean} [options.autoConnect=true]
   * @param {typeof WebSocket} [options.WebSocketImpl]  defaults to global `WebSocket`
   * @param {(text: string) => any} [options.parse=JSON.parse]
   * @param {(value: any) => string} [options.serialize=JSON.stringify]
   */
  constructor(options) {
    super();
    if (!options?.url) throw new TypeError("ReconnectingSocket: url is required");
    this.#options = {
      reconnectDelay: 3000,
      autoConnect: true,
      WebSocketImpl: globalThis.WebSocket,
      parse: JSON.parse,
      serialize: JSON.stringify,
      ...options,
    };
    if (!this.#options.WebSocketImpl) {
      throw new Error("No WebSocket implementation found; pass options.WebSocketImpl");
    }
    if (this.#options.autoConnect) this.connect();
  }

  /** `true` while the connection is open. */
  get connected() {
    return this.#socket?.readyState === OPEN;
  }

  /** (Re)open the connection. Safe to call repeatedly. */
  connect() {
    this.#closedByUser = false;
    clearTimeout(this.#timer);
    this.#teardown();

    const { url, WebSocketImpl, parse, reconnectDelay } = this.#options;
    const ws = new WebSocketImpl(url);
    this.#socket = ws;

    ws.onopen = () => this.emit("open");
    ws.onmessage = (event) => {
      let data;
      try {
        data = parse(event.data);
      } catch (error) {
        this.emit("error", { type: "parse", error, raw: event.data });
        return;
      }
      this.emit("message", data);
    };
    ws.onerror = (error) => this.emit("error", { type: "socket", error });
    ws.onclose = () => {
      this.emit("close");
      if (!this.#closedByUser && reconnectDelay > 0) {
        this.emit("reconnecting", { in: reconnectDelay });
        this.#timer = setTimeout(() => this.connect(), reconnectDelay);
      }
    };
  }

  /**
   * Send a value (serialised to JSON by default).
   * @param {any} message
   * @returns {boolean} `false` if the socket is not open (message dropped)
   */
  send(message) {
    if (!this.connected) return false;
    this.#socket.send(this.#options.serialize(message));
    return true;
  }

  /** Close and stop reconnecting. */
  close() {
    this.#closedByUser = true;
    clearTimeout(this.#timer);
    this.#teardown(true);
    this.#socket = null;
  }

  #teardown(closeSocket = true) {
    const ws = this.#socket;
    if (!ws) return;
    ws.onopen = ws.onmessage = ws.onerror = ws.onclose = null;
    if (closeSocket && ws.readyState <= OPEN) {
      try {
        ws.close();
      } catch {
        /* already closed */
      }
    }
  }
}

module.exports = {
  ReconnectingSocket,
};
