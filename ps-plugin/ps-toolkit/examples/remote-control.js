"use strict";
// Remote-control a Photoshop panel from an external app over WebSocket.
// This re-creates the behaviour of the original plugin's AppState/Svelte
// wiring, but with no UI framework.
//
// Protocol (JSON):
//   -> { "type": "call",   "id": 1, "fn": "align.left", "args": [] }
//   -> { "type": "script", "id": 2, "code": "return app.activeDocument.title" }
//   <- { "type": "result", "id": 1, "ok": true, "data": ... }
//   <- { "type": "selection", "content": { active, bounds } }   (pushed on selection change)

const Sval = require("sval");
const {
  createToolkit,
  ReconnectingSocket,
  createScriptRunner,
  createLogger,
  LogLevel,
} = require("../src/index.js");

const photoshop = require("photoshop");
const uxp = require("uxp");

const log = createLogger({ level: LogLevel.INFO });
const ps = createToolkit({ photoshop, uxp, logger: log });
const registry = ps.createRegistry();

// project-specific commands go next to the generic ones
registry.register("project.layerToSmartObject", async (name) => {
  const folder = await ps.folders.child("root", "smartobject");
  return ps.smartObjects.layerToLinkedFile(folder, name);
});

// optional: scripts. Only enable this for a trusted socket!
const scripts = createScriptRunner({
  Sval,
  globals: {
    uxp,
    photoshop,
    app: photoshop.app,
    core: photoshop.core,
    batchPlay: photoshop.action.batchPlay,
    executeAsModal: photoshop.core.executeAsModal,
    toolkit: ps,
  },
});

const socket = new ReconnectingSocket({ url: "ws://127.0.0.1:1818" });
socket.on("open", () => log.info("socket", "connected"));
socket.on("close", () => log.info("socket", "closed"));
socket.on("reconnecting", ({ in: ms }) => log.info("socket", `retry in ${ms}ms`));

socket.on("message", async (msg) => {
  try {
    if (msg.type === "call") {
      const data = await registry.call(msg.fn, msg.args);
      socket.send({ type: "result", id: msg.id, ok: true, data });
    } else if (msg.type === "script") {
      const res = await scripts.run(msg.code);
      socket.send({
        type: "result",
        id: msg.id,
        ok: res.ok,
        data: res.data,
        error: res.error?.message,
      });
    }
  } catch (error) {
    socket.send({ type: "result", id: msg.id, ok: false, error: String(error?.message ?? error) });
  }
});

// Push selection changes to the server (debounced - Photoshop fires many "set" events)
let timer;
photoshop.action.addNotificationListener(["set"], () => {
  clearTimeout(timer);
  timer = setTimeout(async () => {
    socket.send({ type: "selection", content: await ps.selection.getBounds() });
  }, 100);
});
