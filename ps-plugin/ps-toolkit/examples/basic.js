"use strict";
// Minimal usage inside a UXP panel / script.
const { createToolkit, hexToRgb } = require("../src/index.js");

const ps = createToolkit({
  photoshop: require("photoshop"),
  uxp: require("uxp"),
});

async function demo() {
  // 1. Find and select layers
  const labels = ps.layers.findByName("label");
  await ps.layers.selectByIds(labels.map((l) => l.id));

  // 2. Align them and add a hue/saturation adjustment above
  await ps.align.left();
  await ps.adjustments.add("hueSaturation");

  // 3. Camera Raw: read current values, then change one
  const { settings } = await ps.cameraRaw.read();
  await ps.cameraRaw.apply({ ...settings, clarity: settings.clarity + 10 });

  // 4. Three-colour gradient on a layer named "colorfill"
  await ps.gradient.applyTriColor({
    colors: ["#0b1d3a", "#c0392b", "#f5e6c8"],
    positions: [1200, 2800], // 0..4096
  });

  // 5. Persisted folder -> save PSD + JPEG with automatic numbering
  const folder = await ps.folders.get("exports");
  if (folder) console.log(await ps.documents.saveNumbered(folder));

  // 6. Your own modal work with the raw Photoshop handles
  await ps.modal("Rename all labels", async () => {
    labels.forEach((layer, i) => (layer.name = `label-${i + 1}`));
  });

  console.log(hexToRgb("#ff8800"));
}

module.exports = {
  demo,
};
