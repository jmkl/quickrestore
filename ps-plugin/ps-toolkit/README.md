# ps-toolkit

Framework-free, pure-JavaScript helpers for **Adobe Photoshop UXP plugins**,
extracted from the *leplug-veetwee* plugin. No Svelte, no Vite, no TypeScript
build step - plain CommonJS modules (`require` / `module.exports`) you can copy into any project.

* **Layers** - find, select, show/hide, bounds, move, scale
* **Text stacks** - arrange / distribute / restyle tagged text layers, build text from templates
* **Smart objects** - place files, fit to a selection, convert layers to linked `.psb` files
* **Filters & fills** - Camera Raw smart filter, 3-colour gradient, adjustment layers
* **Documents** - create, save PSD + JPEG with auto-numbering
* **Imaging** - capture the composite or a selection to PNG, read files as data URLs
* **Folders** - remember user-picked folders across sessions (persistent tokens)
* **Network** - auto-reconnecting JSON WebSocket, ComfyUI client
* **Scripting** - run user scripts through an interpreter (e.g. `sval`)
* **Utilities** - `hexToRgb`, `mapRange`, `nextIndex`, base64, sandbox, logger, event emitter, command registry

> **Status:** the pure logic and the exact `batchPlay` descriptors sent are
> covered by 44 automated tests that run against a mocked Photoshop host
> (`npm test`). The descriptors themselves were carried over from the original
> plugin. This repository has **not** been run inside a real Photoshop, so do a
> smoke test on your machine before relying on it.

## Install

Copy the `src/` folder into your project (or `npm install ./ps-toolkit`,
`bun add ./ps-toolkit`). Requires nothing else.

```js
const { createToolkit } = require("ps-toolkit");   // or "./ps-toolkit/src/index.js"
```

The library **never imports `photoshop` or `uxp` itself**. You pass them in. That
means:

* no bundler `external` configuration is needed for this package,
* you can unit-test your own code with a mock host,
* the same code runs wherever you can provide those two objects.

## Quick start

```js
const { createToolkit } = require("ps-toolkit");

const ps = createToolkit({
  photoshop: require("photoshop"),   // required
  uxp: require("uxp"),               // needed for files / folders / smart objects / export
});

// layers
const [logo] = ps.layers.findByName("logo");
await ps.layers.selectById(logo.id);

// align the selected layers to the canvas centre
await ps.align.centerHorizontal(true);

// add a curves adjustment layer
await ps.adjustments.add("curves");

// camera raw on the active layer (converted to a smart object automatically)
await ps.cameraRaw.apply({ clarity: 20, dehaze: 10, sharpen: 30 });

// remember a folder between sessions, then save the document into it
const out = await ps.folders.get("export-folder");   // asks once, then remembers
await ps.documents.saveNumbered(out);
```

Every call that changes the document runs inside `executeAsModal` for you. Just
`await` calls one after another (Photoshop does not allow two modal scopes at once).

## Layout

```
src/
  index.js              public exports
  createToolkit.js      wires everything to one Photoshop host
  registry.js           name -> function registry (remote control)
  core/                 host, modal, utils, logger, emitter, sandbox
  photoshop/            layers, selection, align, adjustments, smartObjects,
                        documents, cameraRaw, gradient, text, templates, imaging, history
  storage/folders.js    persistent folder tokens
  network/              socket.js, comfyui.js, workflows.js
  scripting/runner.js   script runner (bring your own interpreter)
  data/fontMetrics.js   font-size -> height tables + interpolation
examples/               basic usage, remote control over a socket
docs/API.md             full reference
docs/MIGRATION.md       old function -> new function, behaviour changes
test/                   node:test suite with a mock Photoshop host
```

## Using only the pure parts

Everything that does not touch Photoshop can be imported on its own, in Node or a
browser:

```js
const { hexToRgb, mapRange, nextIndex, ReconnectingSocket, ComfyUIClient,
        buildCameraRawDescriptor, uniSansHeight } = require("ps-toolkit");
```

## Building a bundle for UXP

Your plugin bundle still needs `photoshop` and `uxp` as externals (as in your
current `vite.config.ts`) because *your* code calls `require("photoshop")`.
This package adds nothing to that list.

## Security notes

* `createScriptRunner` and `sandbox(string)` execute arbitrary code
  (`new Function` / interpreter). They are **not** security boundaries. Only feed
  them code from sources you trust, and don't expose them on an unauthenticated
  socket.
* `createRegistry()` only calls functions you registered; it cannot resolve
  inherited names like `constructor`.

## Tests

```
npm test
```

See [docs/API.md](docs/API.md) for the reference and
[docs/MIGRATION.md](docs/MIGRATION.md) if you are moving from the original plugin code.
