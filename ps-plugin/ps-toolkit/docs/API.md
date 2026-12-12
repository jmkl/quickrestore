# API reference

All Photoshop-facing functions are **async** and run inside `executeAsModal`
unless noted as *sync*. Await them one after another.

Types are described with JSDoc in the source; this page is the human version.

- [createToolkit](#createtoolkit)
- [ps.modal / ps.host](#psmodal--pshost)
- [ps.layers](#pslayers)
- [ps.selection](#psselection)
- [ps.history](#pshistory)
- [ps.align](#psalign)
- [ps.adjustments](#psadjustments)
- [ps.smartObjects](#pssmartobjects)
- [ps.documents](#psdocuments)
- [ps.cameraRaw](#pscameraraw)
- [ps.gradient](#psgradient)
- [ps.text](#pstext)
- [ps.templates](#pstemplates)
- [ps.imaging](#psimaging)
- [ps.folders](#psfolders)
- [ps.commands() / ps.createRegistry()](#command-registry)
- [ReconnectingSocket](#reconnectingsocket)
- [ComfyUIClient](#comfyuiclient)
- [createScriptRunner](#createscriptrunner)
- [Utilities](#utilities)
- [Logger, Emitter, sandbox](#logger-emitter-sandbox)
- [Font metrics](#font-metrics)

---

## createToolkit

```js
const ps = createToolkit({ photoshop, uxp?, logger?, folderStore? });
```

| option | type | notes |
|---|---|---|
| `photoshop` | module | **required.** `require("photoshop")` |
| `uxp` | module | needed by anything touching files: `smartObjects`, `documents`, `imaging`, `folders` |
| `logger` | `{debug,info,warn,error}` | default: console logger at WARN level |
| `folderStore` | `{ store }` | key/value store for folder tokens; default `localStorage`, else in-memory |

Throws `TypeError` if `photoshop` is missing. Features that need `uxp` throw a clear
error when it was not provided.

Namespaces on the returned object: `layers selection history align adjustments
smartObjects documents cameraRaw gradient text templates imaging folders`, plus
`modal`, `host`, `logger`, `commands()`, `createRegistry()`.

## ps.modal / ps.host

```js
await ps.modal("Command name", async (ctx, descriptor) => { /* PS DOM calls */ return value });
```

Wraps `core.executeAsModal`. **Returns the callback's value** and propagates errors.
Calls may be nested. `ctx.hostControl` gives you `suspendHistory` etc.

`ps.host` = `{ app, action, core, constants, storage, fs, formats, batchPlay }` - the raw handles.

---

## ps.layers

| function | description |
|---|---|
| `multiGet(props?)` | raw `multiGet` batchPlay result. Rows always contain `name`, `layerID` plus `props` |
| `list(props?)` | the rows only: `[{ name, layerID, ...props }]` |
| `findByName(name, root?)` *(sync)* | recursive search through groups; returns DOM layers. `root` defaults to `app.activeDocument.layers` |
| `getActive()` *(sync)* | `activeLayers[0]` |
| `selectById(id)` | select one layer |
| `selectByIds(ids)` | select several |
| `deselectAll()` | |
| `setVisibility(names, visible, { effectsOf? })` | show/hide layers by name; `effectsOf` also shows/hides the *effects* of those layers |
| `getCombinedBounds(layers?)` *(sync)* | `{ top, left, bottom, right, width, height, widest }` using `boundsNoEffects`; defaults to active layers |
| `moveTo(layer, left, top)` | move so top-left lands on the point |
| `scale(layer, percent)` | uniform scale around the centre |
| `rename(layer, name)` / `remove(layer)` / `duplicate(layer)` | |

```js
const rows = await ps.layers.list(["boundsNoEffects"]);
const tops = rows.filter(r => r.name === "title").map(r => r.boundsNoEffects.top._value);
```

## ps.selection

| function | returns |
|---|---|
| `getBounds()` | `{ active: boolean, bounds: { top, bottom, left, right } }` - `active` is true when a selection has width > 0 |
| `selectAll()` | |
| `clear()` | remove the pixel selection |

## ps.history

| function | description |
|---|---|
| `undo()` | step back one history state |
| `suspend(ctx, name, fn)` | run `fn` collapsed into a single history state. Call inside `ps.modal` and pass its `ctx` |

## ps.align

`run(mode, toCanvas = false)` plus shortcuts `left() right() top() bottom()
centerHorizontal() centerVertical()` - each takes `toCanvas`.
`ps.align.Mode` / `AlignMode` holds the raw selector strings.

```js
await ps.align.centerHorizontal(true);   // centre on canvas
```

## ps.adjustments

`add(type, { group = true })`

`type` is a preset name - `curves exposure hueSaturation colorBalance colorLookup
gradientMap` - or a raw adjustment descriptor. `ps.adjustments.types` /
`ADJUSTMENT_TYPES` is the preset table (extend it or pass your own descriptor).
Unknown names throw.

## ps.smartObjects

*Requires `uxp`.*

| function | description |
|---|---|
| `place(entry, { linked = true, convertToLayers = false })` | place a file |
| `placeFitted(entry, bounds, { fallbackHeight, linked = true })` | place, scale to `bounds` height (or `fallbackHeight` / document height if `bounds` has no width), move to `bounds` top-left |
| `convertToSmartObject()` | embedded smart object unless already one; returns `true` if converted |
| `convertToLinked(folder, { fileName })` | convert to a smart object linked to a new empty file in `folder`; returns the file entry |
| `layerToLinkedFile(folder, baseName)` | numbered `.psb`: `baseName_0.psb`, `baseName_1.psb`, ... Renames the layer; returns `{ name, path }` or `undefined` if no layer |

## ps.documents

*Requires `uxp`.*

| function | description |
|---|---|
| `create({ preset = "Thumbnail", artboard = false })` | new document |
| `saveAs(folder, name, { psd = true, jpeg = true, jpegQuality = 10 })` | writes `name.psd` / `name.jpeg`; returns `{ psdPath, jpegPath }` |
| `saveNumbered(folder, options?)` | untitled docs get the next number (`1`, `2`, ...); a doc called `x.psd` overwrites `x.*`; anything else returns `undefined` |

## ps.cameraRaw

| function | description |
|---|---|
| `apply(settings)` | apply Camera Raw to the active layer (smart object created if needed; existing filter is updated) |
| `read()` | `{ applied, settings }`; defaults when nothing applied |
| `applyFilter(descriptor, filterObject?)` | same mechanism for any smart filter descriptor (handles `highPass` blend) |
| `getFilters()` | raw `filterFX` list of the active layer |

Settings (all optional, camelCase): `temp tint texture clarity dehaze sharpen
sharpenRadius(1) sharpenDetail(25) noiseReduction noiseReductionDetail(50)`.

Pure helpers (no Photoshop needed): `buildCameraRawDescriptor(settings)`,
`parseCameraRawDescriptor(filter)`, `DEFAULT_CAMERA_RAW`, `CAMERA_RAW_FILTER`.

Errors are **thrown** (the original swallowed them).

## ps.gradient

```js
await ps.gradient.applyTriColor(
  { colors: ["#112233", "#aa5500", "#ffffff"], positions: [1200, 2800] }, // positions 0..4096
  { layerName: "colorfill", canvasHeight, showGuides: true, guideTimeout: 2000, lock: true },
);
```

Edits the gradient fill layer named `layerName` (throws if missing), optionally
shows two guides at the transitions and removes them after `guideTimeout` ms
(`0` keeps them). `canvasHeight` defaults to the document height.
Pure helper: `buildTriColorDescriptor(top, mid, bottom, posA, posB)`.

## ps.text

"Tagged" layers = layers with the same exact name. Default name
`DEFAULT_TEXT_LAYER_NAME = "dcsmstext_tamper"`; pass `layerName` to change it.

| function | description |
|---|---|
| `listTagged({ layerName })` | `[{ index, layerId, text, top }]` sorted top -> bottom |
| `pipRanges({ layerName, canvasHeight, scale = 4096 })` | tops re-scaled to `0..scale` |
| `arrange({ layerName, gap = 10, padding = 30, canvasHeight, heightOf })` | stack from the bottom up. `heightOf(fontSize)` defaults to the Uni Sans table |
| `distribute({ layerName, padding = 30, align = TextAlign.LEFT, canvasWidth, canvasHeight })` | scale block to canvas width minus padding, pin bottom-left, align |
| `setFont({ postScriptName, family, style })` | restyle the active text layer |
| `measureHeights(from, to)` | `[[size, height], ...]` for building your own metrics table (mutates the active text layer; undo afterwards) |

`TextAlign = { LEFT, CENTER, RIGHT }`.

## ps.templates

```js
await ps.templates.applyTextTemplate(templateEntry, [
  { text: "BREAKING", fontSize: 98, fontHeight: 72, italic: true },
  { text: "NEWS",     fontSize: 80, fontHeight: 59 },
], {
  placeholderName: "dcsmstext",      // text layer inside the template
  taggedName: "dcsmstext_tamper",    // name for generated lines
  gap: 10, padding: 30,
  fonts: { regular: { postScriptName: "UniSansHeavyCAPS", family: "Uni Sans", style: "Heavy CAPS" },
           italic:  { postScriptName: "UniSansHeavyItalicCAPS", family: "Uni Sans", style: "Heavy Italic CAPS" } },
  onProgress: (phase, detail) => {},
});
```

Places the template (as layers), writes one duplicated text layer per line from
the bottom up and distributes the block. Throws if the placeholder layer is absent.
`fontHeight` is *your* measured height per line (e.g. `uniSansHeight(fontSize)`).

## ps.imaging

*Requires `uxp`.*

| function | description |
|---|---|
| `captureComposite(folder, { prefix = "SELECTED_" })` | whole visible image -> new top layer + `<folder>/<name>.png`. Returns `{ name, layer }` (layer stays; remove it with `ps.layers.remove`) |
| `cropSelection(folder, { prefix = "cropped_" })` | current pixel selection -> new layer + PNG. Returns `{ name, layer }` |
| `toDataUrl(entry, mime = "image/png")` | read a file as a base64 data URL |

## ps.folders

*Requires `uxp`.* Persistent-token folder store.

| function | description |
|---|---|
| `get(key, { prompt = true })` | saved folder for `key`; if none, shows the picker and saves the choice. Returns `null` if the user cancels (or `prompt: false` and nothing saved) |
| `choose(key)` | always ask and overwrite |
| `forget(key?)` | clear one saved folder (or all) |
| `child(key, ...names)` | walk below a stored folder; `null` if a step is missing |
| `sessionToken(entry)` | `createSessionToken` shortcut |

Stale tokens are removed automatically.

## Command registry

```js
const registry = ps.createRegistry();             // every ps.* function, flat names
registry.register("my.fn", async (a, b) => a + b); // add your own
await registry.call("align.left");                 // args: array (or a single value)
await registry.call("text.arrange", [{ gap: 20 }]);
registry.list();                                   // ["adjustments.add", "align.bottom", ...]
```

Unknown names (including `constructor`, `__proto__`) throw `Unknown function: <name>`.
`ps.commands()` returns the flat `{ name: fn }` map; `flattenCommands(tree, skip?)`
does the same for any object.

---

## ReconnectingSocket

```js
const socket = new ReconnectingSocket({
  url: "ws://127.0.0.1:1818",
  reconnectDelay: 3000,   // 0 = never reconnect
  autoConnect: true,
  WebSocketImpl,          // default: globalThis.WebSocket
  parse: JSON.parse, serialize: JSON.stringify,
});
```

Events (via `on(event, fn)` -> unsubscribe fn; also `once`, `off`):
`open`, `close`, `message(parsedData)`, `error({ type: "socket" | "parse", ... })`,
`reconnecting({ in: ms })`.

`send(value)` -> `false` if not connected (message is dropped). `connected` getter.
`connect()` / `close()` (close stops reconnecting).

## ComfyUIClient

```js
const comfy = new ComfyUIClient({ serverAddress: "127.0.0.1:8188", secure: false });
const out = await comfy.runPrompt(workflow, { timeout: 300000 });  // { nodeId: [filenames] }
```

Also `queuePrompt(prompt, promptId?)`, `getHistory(id)`, `getImage(filename, subfolder?, type?)`
(-> `ArrayBuffer`). HTTP errors throw. `fetch` and `WebSocketImpl` are injectable.
`buildFaceRestoreWorkflow({ inputName, upscaleModel, removeBackground, size, faceModel })`
is an example workflow builder.

## createScriptRunner

```js
const Sval = require("sval");
const runner = createScriptRunner({ Sval, globals: { app, core, batchPlay } });
const res = await runner.run("return app.activeDocument.title");  // { ok, data } | { ok: false, error }
runner.addGlobals({ extra }); runner.loadHelpers(source);
```

Scripts are wrapped in an `async function` (use `await`/`return`). Never rejects.
**Runs arbitrary code - trusted sources only.**

## Utilities

| export | description |
|---|---|
| `randomName(length = 12)` | random letters/digits |
| `mapRange(value, fromMax, toMax)` | `mapRange(360, 720, 4096) === 2048` |
| `hexToRgb(hex)` | `"#f80"` / `"#ff8800"` -> `[255, 136, 0]`; throws on invalid input |
| `nextIndex(names, { prefix, extension })` | next free number in `name_N.ext` lists (0 if none) |
| `bytesToBase64(bytes)` | works with or without `Buffer` / `btoa` |
| `findNested(obj, key)` | first nested object that owns `key` |
| `sleep(ms)`, `withTimeout(promise, ms, label)` | |
| `tryCatch(fn, onError?)`, `tryCatchAsync(fn, onError?)` | |

## Logger, Emitter, sandbox

```js
const log = createLogger({ level: LogLevel.INFO, sinks: [consoleSink] });
log.info("tag", { any: "value" });  // debug / info / success / warn / error
log.addSink(domSink({ element: document.getElementById("log") }));  // optional DOM output
```

`Emitter`: `on / once / off / emit / removeAllListeners`.

`sandbox(codeOrFn, { timeout, allowAsync, context })` -> `{ success, result | error, executionTime }`;
`sandboxSync`, `safeEval(code, fallback, context)`. Not a security boundary; the timeout
cannot interrupt a synchronous infinite loop.

## Font metrics

`UNI_SANS_METRICS`, `ANTON_METRICS` - `[fontSize, height]` samples.
`createFontHeightLookup(table)` -> `(fontSize) => height` with linear interpolation,
clamped at both ends. Ready-made: `uniSansHeight`, `antonHeight`.
