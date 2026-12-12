"use strict";
// Export the current composite to ComfyUI's input folder, run a workflow,
// and place the result back into the document.
const { createToolkit, ComfyUIClient, buildFaceRestoreWorkflow } = require("../src/index.js");

const ps = createToolkit({ photoshop: require("photoshop"), uxp: require("uxp") });
const comfy = new ComfyUIClient({ serverAddress: "127.0.0.1:8888" });

async function faceRestoreCurrentImage() {
  const input = await ps.folders.child("root", "ComfyUI", "input");
  const output = await ps.folders.child("root", "ComfyUI", "output");

  // 1. snapshot -> PNG in ComfyUI/input, remove the temporary layer afterwards
  const { name, layer } = await ps.imaging.captureComposite(input);
  await ps.layers.remove(layer);

  // 2. run workflow
  const workflow = buildFaceRestoreWorkflow({
    inputName: name,
    upscaleModel: "4x-UltraSharp.pth",
  });
  const outputs = await comfy.runPrompt(workflow); // { "14": ["ComfyUI_00001_.png"] }
  const file = outputs["14"]?.[0];
  if (!file) throw new Error("ComfyUI returned no image");

  // 3. place the result, fitted to the current selection (or document height)
  const entry = await output.getEntry(file);
  const { bounds } = await ps.selection.getBounds();
  await ps.smartObjects.placeFitted(entry, bounds);
}

module.exports = {
  faceRestoreCurrentImage,
};
