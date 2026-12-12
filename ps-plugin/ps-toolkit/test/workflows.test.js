"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { createToolkit } = require("../src/index.js");
const { createMockPhotoshop, layer } = require("./helpers.js");

const uxp = {
  storage: {
    localFileSystem: { createSessionToken: (e) => `tok:${e.name}` },
    formats: { binary: "binary" },
  },
};

test("templates.applyTextTemplate: places, writes N lines, stacks from bottom, duplicates N-1 times", async () => {
  const mp = createMockPhotoshop();
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });

  const placeholder = layer({
    id: 50, name: "dcsmstext", kind: "text",
    boundsNoEffects: { top: 0, left: 0, bottom: 40, right: 300 },
    textItem: { characterStyle: { size: 10 }, contents: "" },
  });
  let dupes = 0;
  placeholder.duplicate = async function () {
    dupes++;
    const copy = layer({ ...this, id: 50 + dupes, boundsNoEffects: { ...this.boundsNoEffects }, textItem: { characterStyle: { size: 10 }, contents: "" } });
    copy.translate = this.translate; // same implementation, bound per-object below
    copy.translate = layer({}).translate;
    mp.doc.layers.push(copy);
    mp.doc.activeLayers = [copy];
    return copy;
  };
  mp.doc.layers = [placeholder];
  mp.doc.activeLayers = [placeholder];

  const lines = [
    { text: "ONE", fontSize: 80, fontHeight: 50 },
    { text: "TWO", fontSize: 90, fontHeight: 60 },
    { text: "THREE", fontSize: 100, fontHeight: 70 },
  ];
  const phases = [];
  await ps.templates.applyTextTemplate({ name: "tpl.psd" }, lines, { gap: 10, padding: 30, onProgress: (p) => phases.push(p) });

  assert.equal(dupes, 2, "duplicates = lines - 1");
  const written = mp.doc.layers.filter((l) => l.name === "dcsmstext_tamper").map((l) => l.textItem.contents);
  assert.deepEqual(written, ["ONE", "TWO", "THREE"]);
  assert.deepEqual(phases, ["place", "line", "line", "line", "done"]);
  // total = 50+60+70 + 2*10 = 200; first y = 720-200-30 = 490
  const tops = mp.doc.layers.filter((l) => l.name === "dcsmstext_tamper").map((l) => l.boundsNoEffects.top);
  assert.equal(tops[0], 490);
  assert.ok(mp.calls.some((c) => c._obj === "placeEvent"));
  assert.ok(mp.calls.some((c) => c._obj === "placedLayerConvertToLayers"));
});

test("templates.applyTextTemplate fails clearly when placeholder is missing", async () => {
  const mp = createMockPhotoshop();
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  mp.doc.layers = [];
  await assert.rejects(
    ps.templates.applyTextTemplate({ name: "t" }, [{ text: "x", fontSize: 1, fontHeight: 1 }]),
    /placeholder layer "dcsmstext" not found/,
  );
});

test("imaging.captureComposite runs the expected action sequence and names the file", async () => {
  const mp = createMockPhotoshop();
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  const pasted = layer({ id: 9, name: "Layer 1" });
  mp.doc.activeLayers = [pasted];
  const r = await ps.imaging.captureComposite({ nativePath: "/out" }, { prefix: "SEL_" });
  const objs = mp.calls.map((c) => c._obj);
  assert.deepEqual(objs, ["show", "set", "flattenImage", "copyEvent", "select", "paste", "move", "exportSelectionAsFileTypePressed"]);
  assert.match(r.name, /^SEL_[a-z0-9]{12}\.png$/);
  assert.equal(pasted.name, r.name.replace(".png", ""));
  assert.equal(mp.calls.at(-1).destFolder, "/out");
});

test("imaging.cropSelection runs flatten/copy/undo/paste/export", async () => {
  const mp = createMockPhotoshop();
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  mp.doc.activeLayers = [layer({ id: 1 })];
  const r = await ps.imaging.cropSelection({ nativePath: "/out" });
  assert.deepEqual(mp.calls.map((c) => c._obj), ["flattenImage", "copyEvent", "select", "paste", "set", "exportSelectionAsFileTypePressed"]);
  assert.match(r.name, /^cropped_/);
});

test("text.distribute selects tagged layers, scales the widest to fit, aligns", async () => {
  const mp = createMockPhotoshop();
  const ps = createToolkit({ photoshop: mp.photoshop });
  const scales = [];
  const mk = (id, w) => layer({
    id, name: "dcsmstext_tamper",
    boundsNoEffects: { top: 600 + id, left: 10, bottom: 640 + id, right: 10 + w },
    scale: async (x, y) => scales.push([id, x, y]),
  });
  const a = mk(1, 300), b = mk(2, 600);
  mp.doc.layers = [a, b];
  mp.doc.activeLayers = [a, b];
  await ps.text.distribute({ padding: 30 });
  // width = max right (610) - min left (10) = 600 -> scale (1280-60)/600*100
  assert.equal(scales.length, 1);
  assert.equal(scales[0][0], 2, "widest layer scaled");
  assert.ok(Math.abs(scales[0][1] - (1220 / 600) * 100) < 1e-9);
  const objs = mp.calls.map((c) => c._obj);
  assert.deepEqual(objs.filter((o) => ["selectNoLayers", "select", "align"].includes(o)), ["selectNoLayers", "select", "align"]);
});

test("modal errors propagate from toolkit calls (no silent swallowing)", async () => {
  const mp = createMockPhotoshop();
  mp.photoshop.action.batchPlay = async () => { throw new Error("PS says no"); };
  const ps = createToolkit({ photoshop: mp.photoshop });
  await assert.rejects(ps.align.left(), /PS says no/);
  await assert.rejects(ps.layers.deselectAll(), /PS says no/);
});
