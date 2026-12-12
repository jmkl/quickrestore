# Migration from the original plugin code

## What was removed

| removed | why |
|---|---|
| `App.svelte`, `main.ts`, `main.css`, `index.html`, `svelte.config.js`, `vite.config.ts`, `uxp.config.ts`, `install.ts` | UI / build tooling (frontend) |
| `AppState.svelte.ts` | Svelte runes state + the message switch. Its message handling is reproduced in `examples/remote-control.js` |
| `Context.ts`, `socketContext.ts`, `tokenContext.ts` | hidden global singletons - replaced by explicit objects (`createToolkit`, `new ReconnectingSocket`) |
| `types/uxp.d.ts`, `@tsockee/*`, `@tsck/lib` types | TypeScript only; behaviour is documented with JSDoc |
| `setLoadingState.ts` | was just "send a socket message"; do that yourself with `socket.send(...)` |
| `appendTemplate_old`, duplicate `applyRawfilterEffect.ts` | deprecated / duplicate of `RawFilter.ts` |
| `Sval` import | now injected into `createScriptRunner({ Sval })` |

## Where each function went

| original | now |
|---|---|
| `fnCall(name, args)` / `fnMap` | `registry.call(name, args)` (`ps.createRegistry()`) |
| `arrangeTextLayer` | `ps.text.arrange` |
| `findLayers(layers, name)` | `ps.layers.findByName(name, layers?)` |
| `modalExecutor(tag, fn)` | `ps.modal(tag, fn)` |
| `selectLayerById` / `selectLayerByIds` / `deselectAll` | `ps.layers.selectById` / `selectByIds` / `deselectAll` |
| `createNewDocument` | `ps.documents.create` |
| `appendLinkedObject(entry, convert, linked)` | `ps.smartObjects.place(entry, { convertToLayers, linked })` |
| `appendLinkedObjectResize` | `ps.smartObjects.placeFitted` |
| `currentLayerToLinkedSmartObject(folder, name)` | `ps.smartObjects.layerToLinkedFile` |
| `currentLayerToSmartObject`, `linkedTempFolder` | `ps.smartObjects.convertToSmartObject`, `convertToLinked` |
| `multiGet` | `ps.layers.multiGet` / `list` |
| `toggleLayer(show)` | `ps.layers.setVisibility(names, show, { effectsOf })` (names were hard-coded before) |
| `alignTextLayer` | `ps.align.run` |
| `alignLeft/Center/Right/justifyCenter` | `ps.align.left() / centerHorizontal() / right() / centerHorizontal(true)` |
| `distributeTextLayers` | `ps.text.distribute` |
| `curve/exposure/colorBalance/hueSaturation` | `ps.adjustments.add("curves" \| "exposure" \| "colorBalance" \| "hueSaturation")` |
| `performSavingFile` | `ps.documents.saveNumbered(folder)`; the `rhc-` channel check and WhatsApp message are app logic - do them in your code |
| `getSelectionBounds` | `ps.selection.getBounds()` |
| `getPipRangeAndTexts` | `ps.text.listTagged()` / `ps.text.pipRanges()` |
| `PatchRawfilterData`, `performRawFilterEffects`, `isLayerHasRawFilterEffects` | `buildCameraRawDescriptor`, `ps.cameraRaw.apply`, `ps.cameraRaw.read` |
| `applyTriColor` | `ps.gradient.applyTriColor` |
| `selectedToImageLayer` | `ps.imaging.captureComposite` |
| `pickCropImage` | `ps.imaging.cropSelection` |
| `currentLayerToImage` | `captureComposite` + `toDataUrl` (+ `layers.remove`); send the socket message yourself |
| `initiateTemplate` | `ps.templates.applyTextTemplate` |
| `undoModalExecutor` | `ps.history.undo` |
| `collectFontHeight` | `ps.text.measureHeights` |
| `TokenHelper` | `ps.folders` (`get`, `child`, ...) |
| `SocketServer` | `ReconnectingSocket` |
| `ComfyUIAPI` | `ComfyUIClient` (+ `buildFaceRestoreWorkflow`) |
| `ScriptExecutor` | `createScriptRunner` |
| `sandbox.ts` | `core/sandbox` + `tryCatch` / `tryCatchAsync` |
| `addLog.ts` (`logger`) | `createLogger`, optional `domSink` |
| `dataset.ts` | `data/fontMetrics` (`uniSansHeight`, `antonHeight`, `createFontHeightLookup`) |
| `genRand`, `mapRange`, `hex2rgb` | `randomName`, `mapRange`, `hexToRgb` |
| `RootFolderType`, `STORAGE`, `TOKEN` constants | not needed; pass your own keys / names to `ps.folders` |

## Behaviour changes (intentional)

1. **Errors are thrown** instead of swallowed (camera raw, templates, layer ops). Wrap calls in `try/catch` where you want the old "ignore" behaviour.
2. **Missing `await`s fixed.** `align*` and adjustment functions previously returned before Photoshop finished; they now resolve when done.
3. **`toBase64Image` placeholder removed.** The original resolved immediately with the empty string `"data:image/png;base64,"` (marked `FIXME`) and deleted the layer a second later. Now `imaging.toDataUrl(entry)` returns the real image and nothing is deleted automatically - call `ps.layers.remove(layer)` yourself.
4. **`selection_mode` -> `active`** in `selection.getBounds()`.
5. **Camera Raw settings are camelCase** (`sharpen_radius` -> `sharpenRadius`, `noise_reduction_detail` -> `noiseReductionDetail`, ...). Map them if your server sends snake_case.
6. **Hard-coded canvas numbers** (`720`, `1280`) now default to the active document's size, so 1280x720 documents behave identically; override with `canvasWidth` / `canvasHeight`. The `4096` gradient scale is still the default.
7. **Hard-coded layer names** are options: `layerName` (default `"dcsmstext_tamper"`), `placeholderName` (default `"dcsmstext"`), gradient `layerName` (default `"colorfill"`).
8. **Template fonts/blocklist**: the `BLOCKLIST` / Uni Sans italic switch is now the `fonts` option. Lines must carry `fontSize` and `fontHeight` (the old `scale` -> `TEXT_SIZE` fallback only existed in the deprecated function). Filter `include` before calling.
9. **`fontHeight` clamps** below the smallest sample to the first sample (it used to return the *last*).
10. **ComfyUI default port is `8188`** (ComfyUI's own default; the original hard-coded `8888`). Pass `serverAddress` to keep `8888`.
11. **Socket events**: `"payload|server"` is now `"message"` (already parsed); a real `"close"` event exists (before, a close was reported as `"error"`); malformed JSON emits `error` with `type: "parse"` instead of vanishing.
12. **Script runner never hangs.** On error the original promise never settled; now you get `{ ok: false, error }`.
13. **Registry is prototype-safe** (`Map`): a remote caller can no longer reach inherited properties by name.
14. **Folder picking is lazy and per-key.** The old `TokenHelper.init()` always prompted for *two* folders (root + temp) up front.
15. **`.psb` numbering** (`layerToLinkedFile`) now only counts files starting with `<baseName>_`; before, any `*_N` file in the folder raised the counter.
16. **Sandbox/logger** no longer touch the DOM unless you add `domSink`.
