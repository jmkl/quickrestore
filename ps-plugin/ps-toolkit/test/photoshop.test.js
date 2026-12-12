"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const {
  createToolkit,
  buildCameraRawDescriptor,
  parseCameraRawDescriptor,
  DEFAULT_CAMERA_RAW,
  buildTriColorDescriptor,
  AlignMode,
  ADJUSTMENT_TYPES,
  createMemoryStore,
} = require("../src/index.js");
const { createMockPhotoshop, layer } = require("./helpers.js");

const make = (opts) => {
  const m = createMockPhotoshop(opts);
  const ps = createToolkit({ photoshop: m.photoshop });
  return { ...m, ps };
};

test("createToolkit validates input", () => {
  assert.throws(() => createToolkit({}), /Photoshop module/);
  assert.throws(() => createToolkit({ photoshop: {} }), /Photoshop module/);
});

test("toolkit exposes namespaces and flat commands", () => {
  const { ps } = make();
  const names = Object.keys(ps.commands());
  for (const n of ["layers.findByName", "align.left", "adjustments.add", "text.arrange", "cameraRaw.apply", "gradient.applyTriColor", "smartObjects.place"]) {
    assert.ok(names.includes(n), `missing ${n}`);
  }
  assert.ok(!names.some((n) => n.startsWith("host.") || n.startsWith("logger.")));
  const registry = ps.createRegistry();
  assert.ok(registry.has("align.left"));
});

test("modal returns the callback result and forwards the command name", async () => {
  const { ps, photoshop } = make();
  assert.equal(await ps.modal("My cmd", async () => 42), 42);
  assert.equal(photoshop.core.modalCalls.at(-1), "My cmd");
  await assert.rejects(ps.modal("x", async () => { throw new Error("inner"); }), /inner/);
});

test("layers.findByName searches groups recursively", () => {
  const { ps, doc } = make();
  const deep = layer({ name: "target", id: 3 });
  doc.layers = [layer({ name: "a" }), layer({ name: "g", kind: "group", layers: [layer({ name: "target", id: 2 }), layer({ kind: "group", name: "g2", layers: [deep] })] })];
  assert.deepEqual(ps.layers.findByName("target").map((l) => l.id), [2, 3]);
  assert.deepEqual(ps.layers.findByName("none"), []);
});

test("layers.selectByIds / deselectAll / setVisibility send the right descriptors", async () => {
  const { ps, calls } = make();
  await ps.layers.selectByIds([4, 5]);
  assert.deepEqual(calls.at(-1), { _obj: "select", _target: [{ _ref: "layer", _id: 4 }, { _ref: "layer", _id: 5 }] });
  await ps.layers.deselectAll();
  assert.equal(calls.at(-1)._obj, "selectNoLayers");
  calls.length = 0;
  await ps.layers.setVisibility(["BG"], false, { effectsOf: ["shadow2"] });
  assert.deepEqual(calls.map((c) => c._obj), ["hide", "hide"]);
  assert.deepEqual(calls[0].null, [{ _ref: "layer", _name: "BG" }]);
  calls.length = 0;
  await ps.layers.setVisibility(["BG"], true);
  assert.deepEqual(calls.map((c) => c._obj), ["show"]);
});

test("layers.list / multiGet", async () => {
  const { ps, calls } = make({ batchPlayResults: [[{ list: [{ name: "x", layerID: 1 }] }]] });
  assert.deepEqual(await ps.layers.list(["textKey"]), [{ name: "x", layerID: 1 }]);
  assert.deepEqual(calls[0].extendedReference[0], ["name", "layerID", "textKey"]);
});

test("layers.getCombinedBounds", () => {
  const { ps, doc } = make();
  const a = layer({ boundsNoEffects: { top: 10, left: 5, bottom: 30, right: 25 } });
  const b = layer({ boundsNoEffects: { top: 0, left: 10, bottom: 20, right: 100 } });
  doc.activeLayers = [a, b];
  const r = ps.layers.getCombinedBounds();
  assert.deepEqual([r.top, r.left, r.bottom, r.right, r.width, r.height], [0, 5, 30, 100, 95, 30]);
  assert.equal(r.widest, b);
});

test("selection.getBounds parses selection and no-selection", async () => {
  const sel = { top: { _value: 1 }, bottom: { _value: 9 }, left: { _value: 2 }, right: { _value: 12 } };
  let m = make({ batchPlayResults: [[{ selection: sel }]] });
  assert.deepEqual(await m.ps.selection.getBounds(), { active: true, bounds: { top: 1, bottom: 9, left: 2, right: 12 } });
  m = make({ batchPlayResults: [[{}]] });
  assert.deepEqual(await m.ps.selection.getBounds(), { active: false, bounds: { top: 0, bottom: 0, left: 0, right: 0 } });
});

test("align helpers", async () => {
  const { ps, calls } = make();
  await ps.align.left();
  assert.equal(calls.at(-1).using._value, AlignMode.LEFT);
  assert.equal(calls.at(-1).alignToCanvas, false);
  await ps.align.centerHorizontal(true);
  assert.equal(calls.at(-1).using._value, "ADSCentersH");
  assert.equal(calls.at(-1).alignToCanvas, true);
});

test("adjustments.add: preset name, raw descriptor, grouping, unknown", async () => {
  const { ps, calls } = make();
  await ps.adjustments.add("curves");
  assert.deepEqual(calls.map((c) => c._obj), ["make", "groupEvent"]);
  assert.equal(calls[0].using.type._obj, "curves");
  calls.length = 0;
  await ps.adjustments.add({ _obj: "levels" }, { group: false });
  assert.deepEqual(calls.map((c) => c._obj), ["make"]);
  await assert.rejects(ps.adjustments.add("nope"), /Unknown adjustment/);
  assert.ok(ADJUSTMENT_TYPES.gradientMap && ADJUSTMENT_TYPES.colorLookup);
});

test("camera raw: build/parse roundtrip + defaults", () => {
  const d = buildCameraRawDescriptor({ temp: 10, clarity: 20 });
  assert.equal(d._obj, "Adobe Camera Raw Filter");
  assert.equal(d.$Temp, 10);
  assert.equal(d.$ShpD, 25);
  const back = parseCameraRawDescriptor(d);
  assert.deepEqual(back, { ...DEFAULT_CAMERA_RAW, temp: 10, clarity: 20 });
});

test("cameraRaw.read returns defaults when nothing applied, values when applied", async () => {
  let m = make({ batchPlayResults: [[{}]] });
  m.doc.activeLayers = [layer({ id: 7 })];
  assert.deepEqual(await m.ps.cameraRaw.read(), { applied: false, settings: { ...DEFAULT_CAMERA_RAW } });

  const desc = buildCameraRawDescriptor({ dehaze: 33 });
  m = make({ batchPlayResults: [[{ smartObject: { filterFX: [{ filter: desc }] } }]] });
  m.doc.activeLayers = [layer({ id: 7 })];
  const r = await m.ps.cameraRaw.read();
  assert.equal(r.applied, true);
  assert.equal(r.settings.dehaze, 33);
});

test("cameraRaw.apply: converts to smart object and applies new filter; updates existing", async () => {
  let m = make({ batchPlayResults: [[{}]] });
  m.doc.activeLayers = [layer({ id: 7, kind: "pixel" })];
  await m.ps.cameraRaw.apply({ temp: 5 });
  assert.deepEqual(m.calls.map((c) => c._obj), ["get", "newPlacedLayer", "Adobe Camera Raw Filter"]);

  const existing = buildCameraRawDescriptor({});
  m = make({ batchPlayResults: [[{ smartObject: { filterFX: [{ filter: existing }] } }]] });
  m.doc.activeLayers = [layer({ id: 7, kind: "smartObject" })];
  await m.ps.cameraRaw.apply({ temp: 9 });
  assert.deepEqual(m.calls.map((c) => c._obj), ["get", "set"]);
  assert.deepEqual(m.calls[1]._target[0], { _ref: "filterFX", _index: 1 });
});

test("gradient: descriptor stops, guides, layer lookup, errors", async () => {
  const d = buildTriColorDescriptor([1, 2, 3], [4, 5, 6], [7, 8, 9], 1000, 3000);
  const stops = d.to.gradient.colors.map((c) => c.location);
  assert.deepEqual(stops, [0, 999, 1000, 3000, 3001]);
  assert.equal(d.to.gradient.colors[0].color.grain, 2);

  const m = make();
  m.doc.layers = [layer({ name: "colorfill", id: 11 })];
  await m.ps.gradient.applyTriColor({ colors: ["#000", "#888888", "#fff"], positions: [1024, 3072] }, { guideTimeout: 0 });
  assert.deepEqual(m.doc.guides.added, [["h", 180], ["h", 540]]); // 1024/4096*720, 3072/4096*720
  const objs = m.calls.map((c) => c._obj);
  assert.deepEqual(objs, ["select", "applyLocking", "set", "applyLocking"]);
  assert.equal(m.calls.at(-1).layerLocking.protectAll, true);

  m.doc.layers = [];
  await assert.rejects(m.ps.gradient.applyTriColor({ colors: ["#000", "#000", "#000"], positions: [1, 2] }), /not found/);
});

test("text.listTagged sorts by top and pipRanges scales", async () => {
  const rows = [
    { name: "dcsmstext_tamper", layerID: 2, textKey: { textKey: "B" }, boundsNoEffects: { top: { _value: 360 } } },
    { name: "other", layerID: 9, boundsNoEffects: { top: { _value: 1 } } },
    { name: "dcsmstext_tamper", layerID: 1, textKey: { textKey: "A" }, boundsNoEffects: { top: { _value: 72 } } },
  ];
  const m = make({ batchPlayResults: [[{ list: rows }], [{ list: rows }]] });
  const items = await m.ps.text.listTagged();
  assert.deepEqual(items.map((i) => [i.index, i.layerId, i.text]), [[0, 1, "A"], [1, 2, "B"]]);
  assert.deepEqual(await m.ps.text.pipRanges(), [410, 2048]);
});

test("text.arrange stacks layers from the bottom", async () => {
  const m = make();
  const mk = (id, top, size) => layer({ id, name: "dcsmstext_tamper", boundsNoEffects: { top, left: 100, bottom: top + 50, right: 200 }, textItem: { characterStyle: { size } } });
  const a = mk(1, 100, 80), b = mk(2, 300, 80);
  m.doc.layers = [b, a];
  await m.ps.text.arrange({ heightOf: () => 50, gap: 10, padding: 30 });
  // total = (50+10)*2+30 = 150 -> start y = 570
  assert.equal(a.boundsNoEffects.top, 570);
  assert.equal(b.boundsNoEffects.top, 630);
  assert.equal(a.boundsNoEffects.left, 30);
});

test("smartObjects.place needs uxp and sends placeEvent", async () => {
  const m = make();
  await assert.rejects(m.ps.smartObjects.place({}), /UXP module/);

  const mp = createMockPhotoshop();
  const uxp = { storage: { localFileSystem: { createSessionToken: (e) => `tok:${e.name}` }, formats: { binary: "b" } } };
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  await ps.smartObjects.place({ name: "f.psd" }, { convertToLayers: true });
  assert.deepEqual(mp.calls.map((c) => c._obj), ["placeEvent", "placedLayerConvertToLayers"]);
  assert.equal(mp.calls[0].null._path, "tok:f.psd");
  assert.equal(mp.calls[0].linked, true);
});

test("smartObjects.layerToLinkedFile numbers files and returns the path", async () => {
  const mp = createMockPhotoshop({ batchPlayResults: [[{}, { using: { _path: "C:/so/hero_3.psb" } }]] });
  const uxp = { storage: { localFileSystem: { createSessionToken: () => "tok" } } };
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  const l = layer({ name: "x" });
  mp.doc.activeLayers = [l];
  const folder = {
    getEntries: async () => [{ name: "hero_0.psb" }, { name: "hero_2.psb" }, { name: "other_9.psb" }],
    createFile: async (name) => ({ name }),
  };
  const r = await ps.smartObjects.layerToLinkedFile(folder, "hero");
  assert.deepEqual(r, { name: "hero_3.psb", path: "C:/so/hero_3.psb" });
  assert.equal(l.name, "hero_3.psb");
});

test("documents.saveNumbered picks the next number / reuses the title", async () => {
  const mp = createMockPhotoshop({ batchPlayResults: [[{ in: { _path: "p1" } }, { in: { _path: "p2" } }], [{ in: { _path: "p3" } }, { in: { _path: "p4" } }]] });
  const uxp = { storage: { localFileSystem: { createSessionToken: (e) => `tok:${e.name}` } } };
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  const created = [];
  const folder = {
    getEntries: async () => [{ name: "1.psd" }, { name: "4.psd" }, { name: "4.jpeg" }],
    createFile: async (name) => (created.push(name), { name, nativePath: `/f/${name}` }),
  };
  mp.doc.title = "Untitled-1";
  const r = await ps.documents.saveNumbered(folder);
  assert.deepEqual(created, ["5.psd", "5.jpeg"]);
  assert.deepEqual(r, { psdPath: "p1", jpegPath: "p2" });

  created.length = 0;
  mp.doc.title = "poster.psd";
  await ps.documents.saveNumbered(folder);
  assert.deepEqual(created, ["poster.psd", "poster.jpeg"]);

  mp.doc.title = "weird.png";
  assert.equal(await ps.documents.saveNumbered(folder), undefined);
});

test("folders store: restore token, pick, forget, child()", async () => {
  const mp = createMockPhotoshop();
  const root = { isFolder: true, getEntry: async (n) => ({ isFolder: true, name: n, getEntry: async (m) => { if (m === "missing") throw new Error("x"); return { name: m }; } }) };
  let picks = 0;
  const uxp = {
    storage: {
      domains: { userDocuments: "docs" },
      localFileSystem: {
        getFolder: async () => (picks++, root),
        createPersistentToken: async () => "T1",
        getEntryForPersistentToken: async (t) => { if (t !== "T1") throw new Error("bad"); return root; },
        createSessionToken: () => "s",
      },
    },
  };
  const store = createMemoryStore();
  const ps = createToolkit({ photoshop: mp.photoshop, uxp, folderStore: { store } });
  assert.equal(await ps.folders.get("root"), root);
  assert.equal(picks, 1);
  assert.equal(store.getItem("root"), "T1");
  assert.equal(await ps.folders.get("root"), root); // cached
  assert.equal(picks, 1);
  assert.equal((await ps.folders.child("root", "ComfyUI", "input")).name, "input");
  assert.equal(await ps.folders.child("root", "ComfyUI", "missing"), null);
  ps.folders.forget("root");
  assert.equal(store.getItem("root"), null);
  assert.equal(await ps.folders.get("nothing", { prompt: false }), null);
  store.setItem("stale", "BAD");
  assert.equal(await ps.folders.get("stale", { prompt: false }), null);
  assert.equal(store.getItem("stale"), null, "stale token removed");
});

test("imaging.toDataUrl", async () => {
  const mp = createMockPhotoshop();
  const uxp = { storage: { formats: { binary: "binary" }, localFileSystem: {} } };
  const ps = createToolkit({ photoshop: mp.photoshop, uxp });
  const entry = { read: async ({ format }) => (assert.equal(format, "binary"), new Uint8Array([104, 105]).buffer) };
  assert.equal(await ps.imaging.toDataUrl(entry), "data:image/png;base64,aGk=");
});
