const {
    createToolkit,
    hexToRgb,
    tryCatch,
    tryCatchAsync,
} = require("./ps-toolkit/src/index.js");
const { app, core, imaging, action } = require("photoshop");
const { entrypoints } = require("uxp");
const Sval = require("./sval.min.js");
const photoshop = require("photoshop");
const uxp = require("uxp");
const ps = createToolkit({ photoshop, uxp });
ps.folders.get();
const interpreter = new Sval({
    ecmaVer: 9,
    sandBox: true,
    sourceType: "script",
});
interpreter.import({
    uxp: require("uxp"),
    os: require("os"),
    fs: require("fs"),
    photoshop: require("photoshop"),
    app: require("photoshop").app,
    core: require("photoshop").core,
    batchPlay: require("photoshop").action.batchPlay,
    executeAsModal: require("photoshop").core.executeAsModal,
});

let ws = null;
let initialized = false;
let lastFaceRestoreLayerId = null;
let processing = false;
let processTimer = null;
/// Last selection state pushed to the server; null forces a resend on connect.
let selectionState = null;
let selectionTimer = null;
let selectionListenerRegistered = false;

const registry = ps.createRegistry();

registry.register("project.layerToSmartObject", async (name) => {
    const folder = await ps.folders.child("root", "smartobject");
    return ps.smartObjects.layerToLinkedFile(folder, name);
});

async function applyCameraRawSettings() {

}
async function readCameraRawSettings() {
    tryCatch(async () => {
        let c = await ps.cameraRaw.read();
        if (c.applied) {
            sendToServer(JSON.stringify({
                status_type: "rawfilter",
                value: c.settings
            }));
        } else {
            sendToServer(JSON.stringify({
                status_type: "rawfilter",
                value: c.settings
            }));
        }
    }).catch((e) => sendError(`error while reading camera raw`));

}
async function appendSmartObject(name, folder = null) {
    tryCatch(name, async () => {
        let file = null;
        if (!folder) {
            file = await ps.folders.child("root", "smartobject", name);
        } else {
            file = await ps.folders.child("root", "texture", folder, name);
        }

        await ps.smartObjects.place(file);
    }).catch((e) => console.error(e));
}
// appendSmartObject("gibran_114077.psb");
// appendSmartObject("Texturelabs_Sky_126XL.jpg", "Sky");
async function appendTemplate(template_name, content, kcp) {
    try {
        let fonts = {
            regular: {
                postScriptName: "UniSansHeavyCAPS",
                family: "Uni Sans",
                style: "Heavy CAPS",
            },
            italic: {
                postScriptName: "UniSansHeavyItalicCAPS",
                family: "Uni Sans",
                style: "Heavy Italic CAPS",
            },
        };
        const folder = await ps.folders.child(
            "root",
            "template",
            template_name,
        );
        await ps.templates.applyTextTemplate(folder, content, {
            placeholderName: "dcsmstext",
            taggedName: "dcsmstext_tamper",
            gap: 0,
            padding: 30,
            fonts: kcp ? null : fonts,
            onProgress: (phase, detail) => {
                sendStatus(`Processing te ${phase}: ${detail}`);
            },
        });
    } catch (e) {
        sendStatus(`failed at ${e}`);
    }
}

async function createSmartObject() {
    await registry.call("project.layerToSmartObject", "test");
}

async function saveToFolder() {
    // 5. Persisted folder -> save PSD + JPEG with automatic numbering
    const folder = await ps.folders.get("exports");
    if (folder) console.log(await ps.documents.saveNumbered(folder));
}
entrypoints.setup({
    panels: {
        quick: {
            show() {
                if (!initialized) {
                    initialized = true;
                    setTimeout(() => connect(), 300);
                    setTimeout(() => {
                        const pb = document.getElementById("processBtn");
                        if (pb)
                            pb.addEventListener("click", () =>
                                handleGetSelection(),
                            );
                        const sb = document.getElementById("subjectBtn");
                        if (sb)
                            sb.addEventListener("click", () =>
                                handleSelectSubject(),
                            );
                        const lsb = document.getElementById("layerSubjectBtn");
                        if (lsb)
                            lsb.addEventListener("click", () =>
                                handleLayerSubject(),
                            );
                        const rl = document.getElementById("reloadBtn");
                        if (rl)
                            rl.addEventListener("click", () =>
                                location.reload(),
                            );
                        const cb = document.getElementById("copyBtn");
                        if (cb)
                            cb.addEventListener("click", () =>
                                copyLayerToClipboard(),
                            );
                    }, 400);
                }
            },
            menuItems: [{ id: "connect", label: "Connect" }],
            invokeMenu(id) {
                handleFlyout(id);
            },
        },
    },
});

function connect() {
    if (
        ws &&
        (ws.readyState === WebSocket.OPEN ||
            ws.readyState === WebSocket.CONNECTING)
    ) {
        updateStatus("already connected/connecting");
        return;
    }
    updateStatus("connecting...");
    ws = new WebSocket("ws://localhost:9001");
    ws.onopen = async () => {
        updateStatus("connected");
        try {
            ws.send(JSON.stringify({ type: "connected", app: "photoshop" }));
        } catch (e) {}
        await listenForSelectionChanges();
        // The server may have restarted while we were disconnected, so always
        // resend the current state instead of relying on the change check.
        selectionState = null;
        broadcastSelectionState();
    };
    ws.onmessage = async (ev) => {
        let msg;
        try {
            msg = JSON.parse(ev.data);
        } catch (e) {
            return;
        }
        if (msg.type === "error") {
            setProcessing(false);
            sendError(msg.message || "Rust error");
            return;
        }
        switch (msg.type) {
            case "call":
                break;
            case "script":
                break;
            case "append_smartobject":
                appendSmartObject(msg.value.name, msg.value.folder);
                break;
            case "create_thumbnail":
                appendTemplate(
                    msg.value.name,
                    msg.value.content,
                    msg.value.kcp,
                );
                break;
            case "get_selection":
                await handleGetSelection();
                break;
            case "select_subject":
                await handleSelectSubject();
                break;
            case "select_layer_subject":
                await handleLayerSubject();
                break;
            case "selection_tool":
                await handleTool("selection");
                break;
            case "image":
                await handlePutImage(msg);
                break;
            case "layer_mask":
                await handleLayerMask(msg);
                break;
            case "copy":
                await copyLayerToClipboard();
                break;
            case "script":
                await handleScript(msg);
                break;
            case "scriptlib":
                await handleScriptLib(msg);
                break;
            case "batchplay":
                await handleBatchPlay(msg);
                break;
            case "adjust":
                queueAdjustment(msg);
                break;
            case "abort":
                updateStatus("aborted");
                setProcessing(false);
                break;
        }
    };
    ws.onclose = () => {
        updateStatus("disconnected");
        ws = null;
    };
    ws.onerror = () => {
        updateStatus("connection error");
    };
}

function updateStatus(text) {
    const el = document.getElementById("status");
    if (el) el.textContent = String(text);
}

// True when the active document has a real (non-empty) pixel selection.
function hasPixelSelection() {
    try {
        const doc = app.activeDocument;
        if (!doc) return false;
        const b = doc.selection && doc.selection.bounds;
        return !!b && b.right > b.left && b.bottom > b.top;
    } catch (e) {
        // Reading bounds throws while there is no selection.
        return false;
    }
}

// Pushes the selection state only when it changed, so the Rust toolbar can
// show/hide the selection-dependent buttons.
function broadcastSelectionState() {
    readCameraRawSettings();
    const active = hasPixelSelection();
    if (active === selectionState) return;
    selectionState = active;
    if (ws && ws.readyState === WebSocket.OPEN) {
        try {
            ws.send(JSON.stringify({ type: "selection_state", active }));
        } catch (e) {}
    }
}

// Marquee drags fire many selection notifications; coalesce them.
function queueSelectionBroadcast() {
    if (selectionTimer) clearTimeout(selectionTimer);
    selectionTimer = setTimeout(() => {
        selectionTimer = null;
        broadcastSelectionState();
    }, 120);
}

// Photoshop event notifications. `select`/`deselect` cover marquee changes,
// `set` covers programmatic selection edits, and document events make sure the
// state follows the active document.
async function listenForSelectionChanges() {
    if (selectionListenerRegistered) return;
    selectionListenerRegistered = true;
    try {
        await action.addNotificationListener(
            ["select", "deselect", "set", "make", "open", "close"],
            () => queueSelectionBroadcast(),
        );
    } catch (e) {
        selectionListenerRegistered = false;
        updateStatus(
            "selection listener failed: " + (e && e.message ? e.message : e),
        );
    }
}

async function sleep(ms) {
    return new Promise((resolve, reject) => {
        setTimeout(() => {
            resolve(0);
        }, ms);
    });
}
function setProcessing(on) {
    processing = on;
    const pb = document.getElementById("processBtn");
    const cb = document.getElementById("copyBtn");
    if (pb) pb.disabled = on;
    if (cb) cb.disabled = on;
    if (processTimer) {
        clearTimeout(processTimer);
        processTimer = null;
    }
    if (on) {
        processTimer = setTimeout(() => {
            processing = false;
            if (pb) pb.disabled = false;
            if (cb) cb.disabled = false;
            updateStatus("Timed out waiting for Rust (30s)");
            processTimer = null;
        }, 30000);
    }
}

function uint8ToBase64(bytes) {
    let binary = "";
    const chunkSize = 0x8000;
    for (let i = 0; i < bytes.length; i += chunkSize) {
        const chunk = bytes.subarray(i, Math.min(i + chunkSize, bytes.length));
        binary += String.fromCharCode.apply(null, chunk);
    }
    return btoa(binary);
}

function base64ToArrayBuffer(b64) {
    const binary = atob(b64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes.buffer;
}

async function handleTool(tool) {
    switch (tool) {
        case "selection":
            break;
    }

    await core.executeAsModal(
        async () => {
            const doc = app.activeDocument;
            if (!doc) {
                sendError("no active document");
                return;
            }
            await action.batchPlay(
                [
                    {
                        _obj: "select",
                        _target: [
                            {
                                _ref: "marqueeRectTool",
                            },
                        ],
                    },
                ],
                {},
            );
            try {
                await doc.selection.deselect();
            } catch (e) {}
            updateStatus("tool selected");
        },
        { commandName: "Tool Selection" },
    );
}

async function handleGetSelection() {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                let sourceBounds = undefined;
                let x = 0,
                    y = 0;
                try {
                    const b = doc.selection && doc.selection.bounds;
                    if (b) {
                        sourceBounds = {
                            left: b.left,
                            top: b.top,
                            right: b.right,
                            bottom: b.bottom,
                        };
                        x = b.left;
                        y = b.top;
                    }
                } catch (e) {}

                if (!sourceBounds) {
                    sendError("make a selection first");
                    return;
                }
                const result = await imaging.getPixels({
                    documentID: doc.id,
                    sourceBounds,
                });

                const imageData = result.imageData;
                const width = imageData.width;
                const height = imageData.height;
                const components = imageData.components;
                const colorSpace = imageData.colorSpace;
                const pixels = await imageData.getData();
                const b64 = uint8ToBase64(pixels);

                if (ws && ws.readyState === WebSocket.OPEN) {
                    ws.send(
                        JSON.stringify({
                            type: "selection",
                            width,
                            height,
                            components,
                            colorSpace,
                            x,
                            y,
                            data: b64,
                        }),
                    );
                    updateStatus("Processing...");
                    setProcessing(true);
                } else {
                    sendError("not connected");
                }
            },
            { commandName: "QuickRestore Get Selection" },
        );
    } catch (e) {
        setProcessing(false);
        sendError(String(e && e.message ? e.message : e));
    }
}

async function handleSelectSubject() {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                // Only process the current selection, not the whole document.
                let sourceBounds = undefined;
                let x = 0,
                    y = 0;
                try {
                    const b = doc.selection && doc.selection.bounds;
                    if (b) {
                        sourceBounds = {
                            left: b.left,
                            top: b.top,
                            right: b.right,
                            bottom: b.bottom,
                        };
                        x = b.left;
                        y = b.top;
                    }
                } catch (e) {}

                if (!sourceBounds) {
                    sendError("make a selection first");
                    return;
                }

                const width = sourceBounds.right - sourceBounds.left;
                const height = sourceBounds.bottom - sourceBounds.top;

                const result = await imaging.getPixels({
                    documentID: doc.id,
                    sourceBounds,
                });
                const imageData = result.imageData;
                const pixels = await imageData.getData();
                const b64 = uint8ToBase64(pixels);

                if (ws && ws.readyState === WebSocket.OPEN) {
                    ws.send(
                        JSON.stringify({
                            type: "select_subject",
                            width: imageData.width,
                            height: imageData.height,
                            components: imageData.components,
                            colorSpace: imageData.colorSpace,
                            x,
                            y,
                            data: b64,
                        }),
                    );
                    updateStatus("Selecting subject...");
                    setProcessing(true);
                } else {
                    sendError("not connected");
                }
            },
            { commandName: "QuickRestore Select Subject" },
        );
    } catch (e) {
        setProcessing(false);
        sendError(String(e && e.message ? e.message : e));
    }
}

async function handleLayerSubject() {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                const layer = doc.activeLayers && doc.activeLayers[0];
                if (!layer) {
                    sendError("no active layer");
                    return;
                }
                // Use the full layer bounds (select subject works on the whole layer).
                let sourceBounds = undefined;
                let x = 0,
                    y = 0;
                try {
                    const b = layer.bounds;
                    if (b) {
                        sourceBounds = {
                            left: b.left,
                            top: b.top,
                            right: b.right,
                            bottom: b.bottom,
                        };
                        x = b.left;
                        y = b.top;
                    }
                } catch (e) {}

                if (!sourceBounds) {
                    sendError("cannot read layer bounds");
                    return;
                }

                const width = sourceBounds.right - sourceBounds.left;
                const height = sourceBounds.bottom - sourceBounds.top;

                const result = await imaging.getPixels({
                    documentID: doc.id,
                    sourceBounds,
                });
                const imageData = result.imageData;
                const pixels = await imageData.getData();
                const b64 = uint8ToBase64(pixels);

                if (ws && ws.readyState === WebSocket.OPEN) {
                    ws.send(
                        JSON.stringify({
                            type: "select_layer_subject",
                            width: imageData.width,
                            height: imageData.height,
                            components: imageData.components,
                            colorSpace: imageData.colorSpace,
                            x,
                            y,
                            data: b64,
                        }),
                    );
                    updateStatus("Selecting layer subject...");
                    setProcessing(true);
                } else {
                    sendError("not connected");
                }
            },
            { commandName: "QuickRestore Select Layer Subject" },
        );
    } catch (e) {
        setProcessing(false);
        sendError(String(e && e.message ? e.message : e));
    }
}

async function handleLayerMask(msg) {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                const rgba = new Uint8Array(base64ToArrayBuffer(msg.data));
                const gray = new Uint8Array(msg.width * msg.height);
                for (let i = 0; i < gray.length; i++) {
                    gray[i] = rgba[i]; // grayscale: single channel
                }
                const maskData = await imaging.createImageDataFromBuffer(gray, {
                    width: msg.width,
                    height: msg.height,
                    components: 1,
                    colorSpace: "Grayscale",
                });
                // Apply to the active layer as a layer mask.
                const layer = doc.activeLayers && doc.activeLayers[0];
                if (!layer) {
                    sendError("no active layer to mask");
                    return;
                }
                // Layer mask coordinates are relative to the layer's own pixel bounds,
                // whereas msg.x/msg.y are document coordinates. The layer-subject mask
                // was captured from the layer bounds and is exactly layer-sized, so it
                // belongs at the layer-local origin (0,0). Using the layer's document
                // position here shifts the mask by that position a second time.
                const maskLeft = msg.name === "layer_subject_mask" ? 0 : msg.x;
                const maskTop = msg.name === "layer_subject_mask" ? 0 : msg.y;
                await imaging.putLayerMask({
                    documentID: doc.id,
                    layerID: layer.id,
                    imageData: maskData,
                    targetBounds: {
                        left: maskLeft,
                        top: maskTop,
                        right: maskLeft + msg.width,
                        bottom: maskTop + msg.height,
                    },
                });
                try {
                    maskData.dispose();
                } catch (e) {}
                updateStatus("subject mask applied");
                sendStatus("subject mask applied");
                sendToServer(JSON.stringify({ type: "done", message: "DONE" }));
                setProcessing(false);
            },
            { commandName: "QuickRestore Apply Layer Mask" },
        );
    } catch (e) {
        setProcessing(false);
        sendError(String(e && e.message ? e.message : e));
    }
}

function sendToServer(data) {
    if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(data);
        setProcessing(true);
    } else {
        sendError("not connected");
    }
}

function sendStatus(text) {
    if (ws && ws.readyState === WebSocket.OPEN) {
        try {
            ws.send(JSON.stringify({ type: "status", message: text }));
        } catch (e) {}
    }
    updateStatus(text);
}

async function handlePutImage(msg) {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                if (msg.path) {
                    // Place as a linked Smart Object instead of pasting bitmap pixels.
                    const uxp = require("uxp");
                    const fs = uxp.storage.localFileSystem;
                    const norm = msg.path.replace(/\\\\/g, "/");
                    let fileEntry = null;
                    try {
                        fileEntry = await fs.getEntryForPath(norm);
                    } catch (e) {
                        // try next
                    }
                    if (!fileEntry) {
                        try {
                            fileEntry = await fs.getEntryForPath(msg.path);
                        } catch (e) {}
                    }
                    if (!fileEntry) {
                        try {
                            fileEntry = await fs.getEntryWithUrl(
                                "file:///" + norm,
                            );
                        } catch (e) {}
                    }
                    if (!fileEntry) {
                        try {
                            fileEntry = await fs.getEntryWithUrl(
                                "file://" + norm,
                            );
                        } catch (e) {}
                    }
                    if (!fileEntry) {
                        sendError("cannot access file: " + msg.path);
                        setProcessing(false);
                        return;
                    }
                    let token = null;
                    try {
                        token = fs.createSessionToken(fileEntry);
                    } catch (e) {
                        sendError("token: " + (e && e.message ? e.message : e));
                        setProcessing(false);
                        return;
                    }
                    const cx = msg.x + msg.width / 2;
                    const cy = msg.y + msg.height / 2;
                    const docCx = doc.width / 2;
                    const docCy = doc.height / 2;
                    try {
                        await action.batchPlay(
                            [
                                {
                                    _obj: "placeEvent",
                                    null: { _path: token, _kind: "local" },
                                    freeTransformCenterState: {
                                        _enum: "freeTransformCenterState",
                                        _value: "QCSAverage",
                                    },
                                    offset: {
                                        _obj: "offset",
                                        horizontal: {
                                            _unit: "pixelsUnit",
                                            _value: cx - docCx,
                                        },
                                        vertical: {
                                            _unit: "pixelsUnit",
                                            _value: cy - docCy,
                                        },
                                    },
                                },
                            ],
                            { synchronousExecution: true },
                        );
                    } catch (e) {
                        sendError(
                            "placeEvent: " + (e && e.message ? e.message : e),
                        );
                        setProcessing(false);
                        return;
                    }
                    // Convert the placed (embedded) layer into a linked Smart Object.
                    try {
                        await action.batchPlay(
                            [
                                {
                                    _obj: "placedLayerConvertToLinked",
                                    _target: [
                                        {
                                            _ref: "layer",
                                            _enum: "ordinal",
                                            _value: "targetEnum",
                                        },
                                    ],
                                    using: { _path: token, _kind: "local" },
                                },
                            ],
                            { synchronousExecution: true },
                        );
                    } catch (e) {
                        // Non-fatal: layer still has pixels from placeEvent.
                    }
                    try {
                        if (doc.activeLayers && doc.activeLayers[0]) {
                            const layer = doc.activeLayers[0];
                            layer.name = msg.name || "face_restore";
                            const constants = require("photoshop").constants;
                            try {
                                const b = layer.bounds;
                                const cw = b.right - b.left;
                                const ch = b.bottom - b.top;
                                if (cw > 0 && ch > 0) {
                                    const sx = (msg.width / cw) * 100;
                                    const sy = (msg.height / ch) * 100;
                                    if (
                                        Math.abs(sx - 100) > 0.01 ||
                                        Math.abs(sy - 100) > 0.01
                                    ) {
                                        await layer.scale(
                                            sx,
                                            sy,
                                            constants.AnchorPosition.TOPLEFT,
                                        );
                                    }
                                }
                            } catch (e) {}
                            try {
                                const b2 = layer.bounds;
                                await layer.translate(
                                    msg.x - b2.left,
                                    msg.y - b2.top,
                                );
                            } catch (e) {}
                            if (msg.name === "face_restore")
                                lastFaceRestoreLayerId = layer.id;
                        }
                    } catch (e) {}
                    try {
                        fileEntry = null;
                    } catch (e) {}

                    setProcessing(false);
                    return;
                }
                if (msg.name === "remove_bg" && lastFaceRestoreLayerId) {
                    const rgba = new Uint8Array(base64ToArrayBuffer(msg.data));
                    const gray = new Uint8Array(msg.width * msg.height);
                    for (let i = 0; i < gray.length; i++) {
                        gray[i] = rgba[i * 4 + 3];
                    }
                    const maskData = await imaging.createImageDataFromBuffer(
                        gray,
                        {
                            width: msg.width,
                            height: msg.height,
                            components: 1,
                            colorSpace: "Grayscale",
                        },
                    );
                    try {
                        await imaging.putLayerMask({
                            documentID: doc.id,
                            layerID: lastFaceRestoreLayerId,
                            imageData: maskData,
                            targetBounds: {
                                left: msg.x,
                                top: msg.y,
                                right: msg.x + msg.width,
                                bottom: msg.y + msg.height,
                            },
                        });
                        try {
                            maskData.dispose();
                        } catch (e) {}
                        updateStatus("mask");
                        sendStatus("masking complete");
                        await sleep(3000);
                        // Resize the restored layer back to the original selection size.
                        try {
                            const _layer = doc.layers.find(
                                (l) => l.id === lastFaceRestoreLayerId,
                            );
                            if (_layer) {
                                const constants =
                                    require("photoshop").constants;
                                const ow =
                                    msg.origWidth || Math.round(msg.width / 2);
                                const oh =
                                    msg.origHeight ||
                                    Math.round(msg.height / 2);
                                const b = _layer.bounds;
                                const cw = b.right - b.left;
                                const ch = b.bottom - b.top;
                                if (cw > 0 && ch > 0) {
                                    const sx = (ow / cw) * 100;
                                    const sy = (oh / ch) * 100;
                                    if (
                                        Math.abs(sx - 100) > 0.01 ||
                                        Math.abs(sy - 100) > 0.01
                                    ) {
                                        await _layer.scale(
                                            sx,
                                            sy,
                                            constants.AnchorPosition.TOPLEFT,
                                        );
                                    }
                                }
                                const b2 = _layer.bounds;
                                await _layer.translate(
                                    msg.x - b2.left,
                                    msg.y - b2.top,
                                );
                            }
                        } catch (e) {}
                        updateStatus("scale to original");
                        sendStatus("scale to original");
                        sendToServer(
                            JSON.stringify({ type: "done", message: "DONE" }),
                        );
                        updateStatus("DONE");
                        setProcessing(false);
                    } catch (e) {
                        try {
                            const _layer = doc.layers.find(
                                (l) => l.id === lastFaceRestoreLayerId,
                            );
                            if (_layer) doc.activeLayers = [_layer];
                            await action.batchPlay(
                                [
                                    {
                                        _obj: "make",
                                        new: { _class: "channel" },
                                        at: {
                                            _ref: "channel",
                                            _enum: "channel",
                                            _value: "mask",
                                        },
                                        using: {
                                            _enum: "userMaskEnabled",
                                            _value: "revealAll",
                                        },
                                    },
                                ],
                                { synchronousExecution: true },
                            );
                        } catch (e2) {
                            updateStatus(
                                "mask create failed: " +
                                    (e2 && e2.message ? e2.message : e2),
                            );
                        }
                        await imaging.putLayerMask({
                            documentID: doc.id,
                            layerID: lastFaceRestoreLayerId,
                            imageData: maskData,
                            targetBounds: {
                                left: msg.x,
                                top: msg.y,
                                right: msg.x + msg.width,
                                bottom: msg.y + msg.height,
                            },
                        });
                        try {
                            maskData.dispose();
                        } catch (e) {}
                        updateStatus("mask");
                        sendStatus("mask");
                        // Resize the restored layer back to the original selection size.
                        try {
                            const _layer = doc.layers.find(
                                (l) => l.id === lastFaceRestoreLayerId,
                            );
                            if (_layer) {
                                const constants =
                                    require("photoshop").constants;
                                const ow =
                                    msg.origWidth || Math.round(msg.width / 2);
                                const oh =
                                    msg.origHeight ||
                                    Math.round(msg.height / 2);
                                const b = _layer.bounds;
                                const cw = b.right - b.left;
                                const ch = b.bottom - b.top;
                                if (cw > 0 && ch > 0) {
                                    const sx = (ow / cw) * 100;
                                    const sy = (oh / ch) * 100;
                                    if (
                                        Math.abs(sx - 100) > 0.01 ||
                                        Math.abs(sy - 100) > 0.01
                                    ) {
                                        await _layer.scale(
                                            sx,
                                            sy,
                                            constants.AnchorPosition.TOPLEFT,
                                        );
                                    }
                                }
                                const b2 = _layer.bounds;
                                await _layer.translate(
                                    msg.x - b2.left,
                                    msg.y - b2.top,
                                );
                            }
                        } catch (e) {}
                        updateStatus("scale to original");
                        sendStatus("scale to original");
                        sendToServer(
                            JSON.stringify({ type: "done", message: "DONE" }),
                        );
                        updateStatus("DONE");
                        setProcessing(false);
                    }
                } else {
                    const buffer = new Uint8Array(
                        base64ToArrayBuffer(msg.data),
                    );
                    const imageData = await imaging.createImageDataFromBuffer(
                        buffer,
                        {
                            width: msg.width,
                            height: msg.height,
                            components: msg.components,
                            colorSpace: msg.colorSpace || "RGB",
                        },
                    );
                    const layer = await doc.createLayer();
                    if (msg.name) {
                        try {
                            layer.name = msg.name;
                        } catch (e) {}
                    }
                    await imaging.putPixels({
                        documentID: doc.id,
                        layerID: layer.id,
                        imageData,
                        targetBounds: {
                            left: msg.x,
                            top: msg.y,
                            right: msg.x + msg.width,
                            bottom: msg.y + msg.height,
                        },
                    });
                    if (msg.name === "face_restore")
                        lastFaceRestoreLayerId = layer.id;
                    try {
                        imageData.dispose();
                    } catch (e) {}
                    updateStatus(`added ${msg.name || "image"}`);
                }
            },
            { commandName: "QuickRestore Put Image" },
        );
    } catch (e) {
        setProcessing(false);
        sendError(String(e && e.message ? e.message : e));
    }
}

async function copyLayerToClipboard() {
    try {
        await core.executeAsModal(
            async () => {
                const doc = app.activeDocument;
                if (!doc) {
                    sendError("no active document");
                    return;
                }
                // Select the entire canvas
                await doc.selection.selectAll();
                // Copy Merged: copies all visible layers flattened, like Edit > Copy Merged
                await action.batchPlay([{ _obj: "copyMerged" }], {});
                // Restore previous state
                try {
                    await doc.selection.deselect();
                } catch (e) {}
                updateStatus("canvas copied to clipboard");
            },
            { commandName: "Copy canvas to clipboard" },
        );
    } catch (e) {
        sendError(String(e && e.message ? e.message : e));
    }
}

async function copyPixelsToClipboard(colorArrayView, width, height) {
    await core.executeAsModal(
        async () => {
            // 1. Temp document sized to the image
            const doc = await app.documents.add({
                width,
                height,
                resolution: 72,
                mode: "RGBColorMode",
                fill: "transparent",
            });

            // 2. Build ImageData from your raw RGBA(or RGB) buffer
            const imageData = await imaging.createImageDataFromBuffer(
                colorArrayView,
                {
                    width,
                    height,
                    components: 4, // 3 if no alpha
                    colorSpace: "RGB",
                    colorProfile: "sRGB IEC61966-2.1",
                    chunky: true, // interleaved RGBARGBA...; false if planar
                },
            );

            // 3. Write to a layer
            const layer = await doc.createLayer({ name: "clip" });
            await imaging.putPixels({
                layerID: layer.id,
                imageData,
                replace: true,
            });
            imageData.dispose();

            // 4. Select all + copy
            await action.batchPlay(
                [
                    {
                        _obj: "set",
                        _target: [{ _ref: "channel", _property: "selection" }],
                        to: { _enum: "ordinal", _value: "allEnum" },
                    },
                    { _obj: "copy" },
                ],
                {},
            );

            // 5. Clean up
            await doc.closeWithoutSaving();
        },
        { commandName: "Copy image to clipboard" },
    );
}

// ----------------------------------------------------------- adjustment knobs
// `batchplay:<channel>:<delta>` in the remapme config arrives here as
// { type: "adjust", channel, delta, range? }. A knob only knows one step, so
// the current value is read from the selected adjustment layer, bumped, clamped
// and written back. Hue/Saturation and Color Balance are the supported kinds.

// `step` is how much one detent moves the value; decimals keeps float steps
// from drifting (exposure is in EV, offset is -0.5..0.5, gamma around 1).
const ADJUST_CHANNELS = {
    hue: { kind: "hueSaturation", key: "hue", min: -180, max: 180 },
    saturation: {
        kind: "hueSaturation",
        key: "saturation",
        min: -100,
        max: 100,
    },
    lightness: { kind: "hueSaturation", key: "lightness", min: -100, max: 100 },
    cyanred: { kind: "colorBalance", index: 0 },
    magentagreen: { kind: "colorBalance", index: 1 },
    yellowblue: { kind: "colorBalance", index: 2 },
    exposure: {
        kind: "exposure",
        key: "exposure",
        min: -20,
        max: 20,
        step: 0.05,
        decimals: 2,
    },
    offset: {
        kind: "exposure",
        key: "offset",
        min: -0.5,
        max: 0.5,
        step: 0.005,
        decimals: 3,
    },
    gamma: {
        kind: "exposure",
        key: "gammaCorrection",
        min: 0.01,
        max: 9.99,
        step: 0.05,
        decimals: 2,
    },
};

const BALANCE_LEVELS = {
    shadows: "shadowLevels",
    midtones: "midtoneLevels",
    highlights: "highlightLevels",
};

// Encoder turns arrive faster than Photoshop commits a modal change, so steps
// for the same knob are summed and applied together a moment later.
let adjustPending = new Map();
let adjustTimer = null;
let adjustRunning = false;

function clamp(value, min, max) {
    return Math.max(min, Math.min(max, value));
}

// One detent -> `step` (!= 1 for the floating-point channels), rounded so the
// values do not creep (0.05 + 0.05 + ... stays 0.15 and not 0.15000000000002).
function stepped(info, before, delta) {
    const step = info.step === undefined ? 1 : info.step;
    const decimals = info.decimals || 0;
    const scale = Math.pow(10, decimals);
    const value = Math.round((before + delta * step) * scale) / scale;
    return clamp(value, info.min, info.max);
}

function queueAdjustment(msg) {
    const info = ADJUST_CHANNELS[msg.channel];
    if (!info) return;
    const range =
        info.kind === "colorBalance"
            ? BALANCE_LEVELS[msg.range] || "midtoneLevels"
            : "master";
    const key = msg.channel + "@" + range;
    const prev = adjustPending.get(key);
    adjustPending.set(key, {
        info,
        range,
        channel: msg.channel,
        delta: (prev ? prev.delta : 0) + (Number(msg.delta) || 0),
    });
    updateStatus(`knob ${msg.channel} ${msg.delta > 0 ? "+" : ""}${msg.delta}`);
    if (adjustTimer) clearTimeout(adjustTimer);
    adjustTimer = setTimeout(flushAdjustments, 40);
}

async function flushAdjustments() {
    adjustTimer = null;
    if (adjustRunning) return; // the running loop picks the pending steps up
    adjustRunning = true;
    try {
        while (adjustPending.size) {
            const batch = Array.from(adjustPending.values());
            adjustPending.clear();
            await applyAdjustments(batch);
        }
    } finally {
        adjustRunning = false;
    }
}

// Reads the selected adjustment layer's raw descriptor. Asking for the
// `adjustment` property is what both Photoshop scripting examples and Alchemist
// output use. For a Hue/Saturation layer it returns
//   [ { adjustment: [ { _obj: "hueSaturation", presetKind, colorize }, ... ] } ]
// where each entry is one channel (the first is master) and channel values are
// omitted while they are 0. Color Balance puts its levels on the entry itself.
async function getAdjustmentDescriptor() {
    try {
        const res = await action.batchPlay(
            [
                {
                    _obj: "get",
                    _target: [
                        { _property: "adjustment" },
                        {
                            _ref: "layer",
                            _enum: "ordinal",
                            _value: "targetEnum",
                        },
                    ],
                },
            ],
            { synchronousExecution: true },
        );
        const out = res && res[0];
        if (out && (out.adjustment !== undefined || shadowOrMidtones(out)))
            return out;
    } catch (e) {
        // No adjustment layer selected; fall through to the plain layer get.
    }
    try {
        const res = await action.batchPlay(
            [
                {
                    _obj: "get",
                    _target: [
                        {
                            _ref: "adjustmentLayer",
                            _enum: "ordinal",
                            _value: "targetEnum",
                        },
                    ],
                },
            ],
            { synchronousExecution: true },
        );
        return res && res[0];
    } catch (e) {
        return null;
    }
}

async function applyAdjustments(batch) {
    try {
        await core.executeAsModal(
            async () => {
                for (const item of batch) {
                    // Re-read per step: the previous step already changed the layer.
                    const desc = await getAdjustmentDescriptor();
                    if (!desc) {
                        sendError("adjust: no adjustment layer selected");
                        return;
                    }
                    if (item.info.kind === "hueSaturation")
                        await nudgeHueSat(desc, item);
                    else if (item.info.kind === "exposure")
                        await nudgeExposure(desc, item);
                    else await nudgeColorBalance(desc, item);
                }
            },
            { commandName: "Remap Adjustment" },
        );
    } catch (e) {
        // Usually "modal state is already active": another QuickRestore operation
        // is running. The step is dropped rather than retried, so the queue can
        // never grow without bound, but the user gets to see why nothing moved.
        sendError("adjust: " + (e && e.message ? e.message : e));
    }
}

// The `adjustment` property read back for a Hue/Saturation layer is a list of
// channel entries: the first is the master, the rest are reds/yellows/...
// A default layer serialises the master as
//   { _obj:"hueSaturation", presetKind, GeneratedPreset, colorize }
// and only adds hue/saturation/lightness once they are not 0. Some builds nest
// the values one level deeper ({ _obj:"hueSaturation", adjustment:[{hue,...}] }).
// Writing needs the values under a `hueSatAdjustmentV2` entry instead — a
// `hueSaturation` entry there is accepted and silently ignored.
const HUE_SAT_KEYS = ["hue", "saturation", "lightness"];
const CUSTOM_PRESET = { _enum: "presetKindType", _value: "presetKindCustom" };

function shadowOrMidtones(obj) {
    return (
        !!obj && (obj.shadowLevels || obj.midtoneLevels || obj.highlightLevels)
    );
}

function isHueSatChannel(obj) {
    return (
        !!obj &&
        typeof obj === "object" &&
        (obj._obj === "hueSaturation" ||
            obj._obj === "hueSatAdjustmentV2" ||
            HUE_SAT_KEYS.some((k) => k in obj))
    );
}

// Channel entries of an adjustment descriptor, whether `adjustment` is a list,
// a single object, or the descriptor already is one channel.
function adjustmentChannels(desc) {
    if (!desc || typeof desc !== "object") return null;
    const adj = desc.adjustment;
    if (Array.isArray(adj)) return adj;
    if (adj && typeof adj === "object") return [adj];
    return desc._obj ? [desc] : null;
}

function channelDescriptor(desc) {
    const list = adjustmentChannels(desc);
    return list && list.length ? list[0] : desc;
}

function hueSatValues(obj) {
    const values = {};
    for (const k of HUE_SAT_KEYS) values[k] = Number(obj && obj[k]) || 0;
    return values;
}

function hueSatMaster(desc) {
    if (!desc || typeof desc !== "object") return null;
    const list = adjustmentChannels(desc);
    const first = list && list.length ? list[0] : null;
    const pick = first && (isHueSatChannel(first) ? first : null);
    if (pick) {
        if (pick.adjustment === undefined) return pick;
        const inner = channelDescriptor(pick);
        return inner && isHueSatChannel(inner) ? inner : pick;
    }
    if (isHueSatChannel(desc)) return desc;
    return desc.master && isHueSatChannel(desc.master) ? desc.master : null;
}

async function nudgeHueSat(desc, item) {
    const master = hueSatMaster(desc);
    if (!master) {
        sendError(
            `adjust: not hue/saturation: ${JSON.stringify(desc).slice(0, 300)}`,
        );
        return;
    }
    const key = item.info.key;
    const values = hueSatValues(master);
    const before = values[key];
    const value = clamp(before + item.delta, item.info.min, item.info.max);
    if (value === before) {
        updateStatus(`${key} ${value} (limit)`);
        return;
    }
    values[key] = value;

    // The master entry goes back as hueSatAdjustmentV2; any per-range entries
    // read from the layer are kept so they are not reset.
    const channel = Object.assign({ _obj: "hueSatAdjustmentV2" }, values);
    if (master.colorize !== undefined) channel.colorize = master.colorize;
    const siblings = (adjustmentChannels(desc) || []).slice(1);
    const build = (extra) =>
        Object.assign(
            { _obj: "hueSaturation", adjustment: [channel].concat(siblings) },
            extra,
        );
    const attempts = [
        () => build({ presetKind: CUSTOM_PRESET, colorize: !!master.colorize }),
        () => build({}),
    ];
    let got = before;
    for (const attempt of attempts) {
        try {
            await setAdjustment(attempt());
        } catch (e) {
            sendError("adjust: " + (e && e.message ? e.message : e));
            continue;
        }
        got = await readHueSat(key);
        if (got === value) {
            updateStatus(`${key} ${value}`);
            return;
        }
    }
    sendError(`adjust: ${key} stayed at ${got} (wanted ${value})`);
}

async function readHueSat(key) {
    const master = hueSatMaster(await getAdjustmentDescriptor());
    return master ? hueSatValues(master)[key] : null;
}

// Exposure adjustment layer: { _obj:"exposure", exposure, offset,
// gammaCorrection } — all doubles, and a fresh layer omits the ones at their
// default (0 EV, 0 offset, 1.0 gamma).
function exposureValues(ch) {
    return {
        exposure: Number(ch && ch.exposure) || 0,
        offset: Number(ch && ch.offset) || 0,
        gammaCorrection:
            ch && ch.gammaCorrection !== undefined
                ? Number(ch.gammaCorrection)
                : 1,
    };
}

function near(a, b) {
    return a !== null && Math.abs(a - b) < 0.0005;
}

async function nudgeExposure(desc, item) {
    const ch = channelDescriptor(desc);
    if (!ch || ch._obj !== "exposure") {
        sendError(`adjust: not exposure: ${JSON.stringify(ch).slice(0, 300)}`);
        return;
    }
    const key = item.info.key;
    const values = exposureValues(ch);
    const before = values[key];
    const value = stepped(item.info, before, item.delta);
    if (value === before) {
        updateStatus(`${key} ${value} (limit)`);
        return;
    }
    values[key] = value;

    const build = (extra) => Object.assign({ _obj: "exposure" }, values, extra);
    const attempts = [
        () => build({ presetKind: CUSTOM_PRESET }),
        () => build({}),
    ];
    let got = before;
    for (const attempt of attempts) {
        try {
            await setAdjustment(attempt());
        } catch (e) {
            sendError("adjust: " + (e && e.message ? e.message : e));
            continue;
        }
        got = await readExposure(key);
        if (near(got, value)) {
            updateStatus(`${key} ${value}`);
            return;
        }
    }
    sendError(`adjust: ${key} stayed at ${got} (wanted ${value})`);
}

async function readExposure(key) {
    const ch = channelDescriptor(await getAdjustmentDescriptor());
    return ch && ch._obj === "exposure" ? exposureValues(ch)[key] : null;
}

async function nudgeColorBalance(desc, item) {
    const range = item.range;
    const balance = channelDescriptor(desc);
    if (
        !balance ||
        balance._obj !== "colorBalance" ||
        !Array.isArray(balance[range])
    ) {
        sendError(
            `adjust: not color balance: ${JSON.stringify(balance).slice(0, 300)}`,
        );
        return;
    }
    const levels = balance[range].slice();
    const before = levels[item.info.index] || 0;
    const value = clamp(before + item.delta, -100, 100);
    if (value === before) {
        updateStatus(`${item.channel} ${value} (limit)`);
        return;
    }
    levels[item.info.index] = value;

    const to = { _obj: "colorBalance" };
    for (const k of ["shadowLevels", "midtoneLevels", "highlightLevels"]) {
        const v = k === range ? levels : balance[k];
        if (Array.isArray(v)) to[k] = v;
    }
    if (balance.preserveLuminosity !== undefined) {
        to.preserveLuminosity = balance.preserveLuminosity;
    }
    await setAdjustment(to);

    const after = channelDescriptor(await getAdjustmentDescriptor());
    const got =
        after && Array.isArray(after[range])
            ? after[range][item.info.index]
            : null;
    if (got !== value) {
        sendError(`adjust: ${item.channel} stayed at ${got} (wanted ${value})`);
        return;
    }
    updateStatus(`${item.channel} ${value}`);
}

async function setAdjustment(to) {
    await action.batchPlay(
        [
            {
                _obj: "set",
                _target: [
                    {
                        _ref: "adjustmentLayer",
                        _enum: "ordinal",
                        _value: "targetEnum",
                    },
                ],
                to,
            },
        ],
        { synchronousExecution: true },
    );
}
async function handleScriptLib(msg) {
    interpreter.run(msg.script);
}
async function handleScript(msg) {
    const script = msg.script;

    try {
        interpreter.run(`
    "use strict";
    async function userCode(){${script}};
    exports.returnValue = userCode();
`);
        const res = await interpreter.exports.returnValue;
        return res;
    } catch (e) {
        sendError(`script: ${e && e.message ? e.message : e}`);
    }
}
async function handleBatchPlay(msg) {
    const commands = Array.isArray(msg.commands)
        ? msg.commands
        : [msg.commands];
    if (!commands.length) return;
    try {
        await core.executeAsModal(
            async () => {
                await action.batchPlay(commands, {
                    synchronousExecution: true,
                });
            },
            { commandName: "Remap BatchPlay" },
        );
    } catch (e) {
        sendError(String(e && e.message ? e.message : e));
    }
}

function sendError(message) {
    if (ws && ws.readyState === WebSocket.OPEN) {
        try {
            ws.send(JSON.stringify({ type: "error", message }));
        } catch (e) {}
    }
    updateStatus("error: " + message);
}

function handleFlyout(id) {
    switch (id) {
        case "connect": {
            if (ws && ws.readyState === WebSocket.OPEN) {
                updateStatus("already connected");
            } else {
                connect();
            }
            break;
        }
    }
}
