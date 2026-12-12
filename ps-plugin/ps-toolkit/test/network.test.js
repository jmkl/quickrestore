"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { ReconnectingSocket, ComfyUIClient, buildFaceRestoreWorkflow, createScriptRunner } = require("../src/index.js");

class FakeWS {
  static instances = [];
  constructor(url) { this.url = url; this.readyState = 0; this.sent = []; this.listeners = {}; FakeWS.instances.push(this); }
  addEventListener(t, fn) { (this.listeners[t] ??= []).push(fn); }
  send(d) { this.sent.push(d); }
  close() { this.readyState = 3; }
  open() { this.readyState = 1; this.onopen?.(); (this.listeners.open ?? []).forEach((f) => f({})); }
  message(d) { this.onmessage?.({ data: d }); (this.listeners.message ?? []).forEach((f) => f({ data: d })); }
  drop() { this.readyState = 3; this.onclose?.(); }
}

test("ReconnectingSocket: open, parse, send, reconnect, close", async () => {
  FakeWS.instances = [];
  const s = new ReconnectingSocket({ url: "ws://x", WebSocketImpl: FakeWS, reconnectDelay: 10 });
  const events = [];
  s.on("open", () => events.push("open"));
  s.on("close", () => events.push("close"));
  s.on("message", (m) => events.push(["msg", m]));
  s.on("error", (e) => events.push(["err", e.type]));

  assert.equal(s.send({ a: 1 }), false); // not open yet
  FakeWS.instances[0].open();
  assert.equal(s.send({ a: 1 }), true);
  assert.equal(FakeWS.instances[0].sent[0], '{"a":1}');
  FakeWS.instances[0].message('{"type":"hi"}');
  FakeWS.instances[0].message("not json");
  FakeWS.instances[0].drop();
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(FakeWS.instances.length, 2, "reconnected");
  assert.deepEqual(events, ["open", ["msg", { type: "hi" }], ["err", "parse"], "close"]);

  s.close();
  FakeWS.instances[1].drop?.();
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(FakeWS.instances.length, 2, "no reconnect after close()");
});

test("ComfyUIClient.runPrompt resolves with output file names", async () => {
  FakeWS.instances = [];
  const fetchCalls = [];
  const fetchMock = async (url, init) => {
    fetchCalls.push([url, init]);
    if (url.endsWith("/prompt")) return { ok: true, json: async () => ({}) };
    const id = JSON.parse(fetchCalls.find(([u]) => u.endsWith("/prompt"))[1].body).prompt_id;
    return { ok: true, json: async () => ({ [id]: { outputs: { 14: { images: [{ filename: "a.png" }] }, 99: {} } } }) };
  };
  const c = new ComfyUIClient({ fetch: fetchMock, WebSocketImpl: FakeWS, clientId: "cid" });
  const p = c.runPrompt({ 1: {} });
  const ws = FakeWS.instances[0];
  assert.match(ws.url, /^ws:\/\/127\.0\.0\.1:8188\/ws\?clientId=cid$/);
  ws.open();
  await new Promise((r) => setTimeout(r, 5));
  const promptId = JSON.parse(fetchCalls[0][1].body).prompt_id;
  ws.message(JSON.stringify({ type: "executing", data: { node: "5", prompt_id: promptId } })); // ignored
  ws.message(JSON.stringify({ type: "executing", data: { node: null, prompt_id: promptId } }));
  assert.deepEqual(await p, { 14: ["a.png"], 99: [] });
});

test("ComfyUIClient.runPrompt times out", async () => {
  FakeWS.instances = [];
  const c = new ComfyUIClient({ fetch: async () => ({ ok: true, json: async () => ({}) }), WebSocketImpl: FakeWS });
  await assert.rejects(c.runPrompt({}, { timeout: 20 }), /timed out/);
});

test("buildFaceRestoreWorkflow", () => {
  const w = buildFaceRestoreWorkflow({ inputName: "in.png", upscaleModel: "m.pth" });
  assert.equal(w[10].inputs.image, "in.png");
  assert.equal(w[13].inputs.model_name, "m.pth");
  assert.equal(w[16], undefined);
  assert.ok(buildFaceRestoreWorkflow({ inputName: "i", upscaleModel: "m", removeBackground: true })[16]);
});

test("script runner: ok, error and concurrent results don't collide", async () => {
  // tiny fake interpreter that evals with exports/globals
  class FakeSval {
    constructor() { this.exports = {}; this.g = {}; }
    import(o) { Object.assign(this.g, o); }
    run(code) { new Function("exports", ...Object.keys(this.g), code)(this.exports, ...Object.values(this.g)); }
  }
  const runner = createScriptRunner({ Sval: FakeSval, globals: { two: 2 } });
  assert.deepEqual(await runner.run("return two * 21"), { ok: true, data: 42 });
  const bad = await runner.run("throw new Error('nope')");
  assert.equal(bad.ok, false);
  assert.equal(bad.error.message, "nope");
  const syntax = await runner.run("this is not js");
  assert.equal(syntax.ok, false);
  const [a, b] = await Promise.all([runner.run("return 'a'"), runner.run("return 'b'")]);
  assert.deepEqual([a.data, b.data], ["a", "b"]);
});
