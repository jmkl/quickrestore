"use strict";
/**
 * Example ComfyUI workflow builders (API format). Copy and adapt for your nodes.
 * @module network/workflows
 */

/**
 * Face restore (ReActor) -> upscale -> optional background removal.
 * Needs the ReActor, "LoadResizeImageMask512" and Inspyrenet nodes installed.
 *
 * @param {object} options
 * @param {string} options.inputName     file name in ComfyUI's input folder
 * @param {string} options.upscaleModel  e.g. "4x-UltraSharp.pth"
 * @param {boolean} [options.removeBackground=false]  add a second output with the background removed (node "16")
 * @param {number} [options.size=512]
 * @param {string} [options.faceModel="GFPGANv1.4.pth"]
 * @returns {object}
 */
function buildFaceRestoreWorkflow({
  inputName,
  upscaleModel,
  removeBackground = false,
  size = 512,
  faceModel = "GFPGANv1.4.pth",
}) {
  const base = {
    10: {
      inputs: { image: inputName, value: size },
      class_type: "LoadResizeImageMask512",
      _meta: { title: "Load Image n Resize" },
    },
    11: {
      inputs: {
        facedetection: "retinaface_resnet50",
        model: faceModel,
        visibility: 1,
        codeformer_weight: 0.5,
        image: ["10", 0],
      },
      class_type: "ReActorRestoreFace",
      _meta: { title: "Restore Face" },
    },
    12: {
      inputs: { upscale_model: ["13", 0], image: ["11", 0] },
      class_type: "ImageUpscaleWithModel",
      _meta: { title: "Upscale Image (using Model)" },
    },
    13: {
      inputs: { model_name: upscaleModel },
      class_type: "UpscaleModelLoader",
      _meta: { title: "Load Upscale Model" },
    },
    14: {
      inputs: { filename_prefix: "ComfyUI", images: ["12", 0] },
      class_type: "SaveImage",
      _meta: { title: "Image" },
    },
    15: {
      inputs: { torchscript_jit: "default", image: ["12", 0] },
      class_type: "InspyrenetRembg",
      _meta: { title: "Inspyrenet Rembg" },
    },
  };
  if (!removeBackground) return base;
  return {
    ...base,
    16: {
      inputs: { filename_prefix: "RemBG", images: ["15", 0] },
      class_type: "SaveImage",
      _meta: { title: "MASK" },
    },
  };
}

module.exports = {
  buildFaceRestoreWorkflow,
};
