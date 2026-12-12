"use strict";
/**
 * Small ComfyUI HTTP + WebSocket client.
 * @module network/comfyui
 */
const { randomName } = require("../core/utils.js");

const uuid = () =>
  globalThis.crypto?.randomUUID?.() ??
  `${randomName(8)}-${randomName(4)}-${randomName(4)}-${randomName(4)}-${randomName(12)}`;

class ComfyUIClient {
  /**
   * @param {object} [options]
   * @param {string} [options.serverAddress="127.0.0.1:8188"]  `host:port`
   * @param {string} [options.clientId]
   * @param {typeof fetch} [options.fetch]
   * @param {typeof WebSocket} [options.WebSocketImpl]
   * @param {boolean} [options.secure=false]  use https / wss
   */
  constructor({
    serverAddress = "127.0.0.1:8188",
    clientId = uuid(),
    fetch: fetchImpl = globalThis.fetch,
    WebSocketImpl = globalThis.WebSocket,
    secure = false,
  } = {}) {
    this.serverAddress = serverAddress;
    this.clientId = clientId;
    this.fetch = fetchImpl;
    this.WebSocketImpl = WebSocketImpl;
    this.http = `${secure ? "https" : "http"}://${serverAddress}`;
    this.ws = `${secure ? "wss" : "ws"}://${serverAddress}`;
  }

  /**
   * Queue a workflow (ComfyUI "API format" object).
   * @param {object} prompt
   * @param {string} [promptId]
   * @returns {Promise<any>}
   */
  async queuePrompt(prompt, promptId = uuid()) {
    const response = await this.fetch(`${this.http}/prompt`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt, client_id: this.clientId, prompt_id: promptId }),
    });
    if (!response.ok) {
      throw new Error(`ComfyUI /prompt failed: ${response.status} ${await response.text()}`);
    }
    return response.json();
  }

  /** @param {string} promptId */
  async getHistory(promptId) {
    const response = await this.fetch(`${this.http}/history/${promptId}`);
    if (!response.ok) throw new Error(`ComfyUI /history failed: ${response.status}`);
    return response.json();
  }

  /**
   * Download an output image.
   * @param {string} filename
   * @param {string} [subfolder=""]
   * @param {string} [type="output"]
   * @returns {Promise<ArrayBuffer>}
   */
  async getImage(filename, subfolder = "", type = "output") {
    const params = new URLSearchParams({ filename, subfolder, type });
    const response = await this.fetch(`${this.http}/view?${params}`);
    if (!response.ok) throw new Error(`ComfyUI /view failed: ${response.status}`);
    return response.arrayBuffer();
  }

  /**
   * Queue a workflow and wait until it finishes.
   *
   * @param {object} prompt  workflow (API format)
   * @param {object} [options]
   * @param {number} [options.timeout=300000]  ms before giving up
   * @returns {Promise<Record<string, string[]>>}  node id -> output image file names
   */
  runPrompt(prompt, { timeout = 300000 } = {}) {
    return new Promise((resolve, reject) => {
      const promptId = uuid();
      const ws = new this.WebSocketImpl(`${this.ws}/ws?clientId=${this.clientId}`);
      let settled = false;

      const finish = (fn, value) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        try {
          ws.close();
        } catch {
          /* ignore */
        }
        fn(value);
      };
      const timer = setTimeout(
        () => finish(reject, new Error(`ComfyUI prompt timed out after ${timeout}ms`)),
        timeout,
      );

      ws.addEventListener("open", () => {
        this.queuePrompt(prompt, promptId).catch((e) => finish(reject, e));
      });

      ws.addEventListener("message", async (event) => {
        if (typeof event.data !== "string") return; // binary preview frames
        let message;
        try {
          message = JSON.parse(event.data);
        } catch {
          return;
        }
        if (message.type !== "executing") return;
        const { node, prompt_id } = message.data ?? {};
        if (node !== null || prompt_id !== promptId) return;

        try {
          const history = await this.getHistory(promptId);
          const outputs = history[promptId]?.outputs ?? {};
          const result = {};
          for (const [nodeId, output] of Object.entries(outputs)) {
            result[nodeId] = (output.images ?? []).map((img) => img.filename);
          }
          finish(resolve, result);
        } catch (error) {
          finish(reject, error);
        }
      });

      ws.addEventListener("error", (error) => finish(reject, error));
    });
  }
}

module.exports = {
  ComfyUIClient,
};
