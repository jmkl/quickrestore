"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const {
  randomName,
  mapRange,
  hexToRgb,
  nextIndex,
  bytesToBase64,
  findNested,
  tryCatch,
  tryCatchAsync,
  withTimeout,
  sandbox,
  sandboxSync,
  safeEval,
  createFontHeightLookup,
  uniSansHeight,
  antonHeight,
  Emitter,
  createRegistry,
  flattenCommands,
} = require("../src/index.js");

test("randomName has requested length", () => {
  assert.equal(randomName().length, 12);
  assert.equal(randomName(30).length, 30);
});

test("mapRange scales and rounds", () => {
  assert.equal(mapRange(360, 720, 4096), 2048);
  assert.equal(mapRange(0, 720, 4096), 0);
});

test("hexToRgb handles #rrggbb, rgb shorthand, no hash; rejects junk", () => {
  assert.deepEqual(hexToRgb("#ff8000"), [255, 128, 0]);
  assert.deepEqual(hexToRgb("03F"), [0, 51, 255]);
  assert.throws(() => hexToRgb("nope"), TypeError);
});

test("nextIndex", () => {
  assert.equal(nextIndex([]), 0);
  assert.equal(nextIndex(["a_0.psb", "a_3.psb", "b_9.psb"], { prefix: "a_", extension: ".psb" }), 4);
  assert.equal(nextIndex(["1.psd", "2.psd", "x.jpeg"], { extension: ".psd" }), 3);
});

test("bytesToBase64 matches Buffer and the pure fallback is correct", () => {
  const bytes = new Uint8Array([0, 1, 2, 250, 251, 252, 253]);
  assert.equal(bytesToBase64(bytes), Buffer.from(bytes).toString("base64"));
  const saved = globalThis.Buffer;
  globalThis.Buffer = undefined;
  try {
    for (const len of [0, 1, 2, 3, 4, 5]) {
      const b = bytes.slice(0, len);
      assert.equal(bytesToBase64(b), saved.from(b).toString("base64"), `len ${len}`);
    }
  } finally {
    globalThis.Buffer = saved;
  }
});

test("findNested finds a key deep in batchPlay results", () => {
  const r = [{ a: [{ b: { _path: "C:/x.psb" } }] }];
  assert.equal(findNested(r, "_path")._path, "C:/x.psb");
  assert.equal(findNested(r, "missing"), undefined);
});

test("tryCatch / tryCatchAsync", async () => {
  assert.equal(tryCatch(() => { throw new Error("x"); }, () => 5), 5);
  assert.equal(tryCatch(() => { throw new Error("x"); }), undefined);
  assert.equal(await tryCatchAsync(async () => { throw new Error("x"); }, () => 7), 7);
});

test("withTimeout rejects slow promises", async () => {
  await assert.rejects(withTimeout(new Promise(() => {}), 20, "slow"), /slow timed out/);
  assert.equal(await withTimeout(Promise.resolve(1), 50), 1);
});

test("sandbox", async () => {
  assert.equal((await sandbox("return x + y", { context: { x: 1, y: 2 } })).result, 3);
  assert.equal((await sandbox("return await Promise.resolve(4)", { allowAsync: true })).result, 4);
  const err = await sandbox(() => { throw new RangeError("boom"); });
  assert.equal(err.success, false);
  assert.equal(err.error.name, "RangeError");
  const slow = await sandbox(() => new Promise(() => {}), { timeout: 20 });
  assert.equal(slow.error.name, "TimeoutError");
  assert.equal(sandboxSync("return 2*3").result, 6);
  assert.equal(safeEval("throw new Error('x')", "fallback"), "fallback");
});

test("font height lookup interpolates and clamps", () => {
  assert.equal(uniSansHeight(80), 59);
  assert.equal(uniSansHeight(120), 88);
  assert.equal(uniSansHeight(10), 59);   // clamped low
  assert.equal(uniSansHeight(999), 88);  // clamped high
  assert.equal(antonHeight(81), 72);     // between 80:71 and 82:73
  const f = createFontHeightLookup([[10, 100], [20, 200]]);
  assert.equal(f(15), 150);
  assert.throws(() => createFontHeightLookup([]));
});

test("Emitter: on/once/off and listener isolation", () => {
  const e = new Emitter();
  const seen = [];
  e.on("x", (v) => seen.push(["a", v]));
  e.once("x", (v) => seen.push(["once", v]));
  e.on("x", () => { throw new Error("bad listener"); });
  const origErr = console.error; console.error = () => {};
  e.emit("x", 1); e.emit("x", 2);
  console.error = origErr;
  assert.deepEqual(seen, [["a", 1], ["once", 1], ["a", 2]]);
});

test("registry blocks inherited names and wraps single args", async () => {
  const r = createRegistry().register("add", (a, b = 0) => a + b);
  assert.equal(await r.call("add", [1, 2]), 3);
  assert.equal(await r.call("add", 5), 5);
  await assert.rejects(r.call("constructor"), /Unknown function/);
  await assert.rejects(r.call("__proto__"), /Unknown function/);
  assert.deepEqual(Object.keys(flattenCommands({ a: { b: () => 1 }, c: () => 2 })).sort(), ["a.b", "c"]);
});
