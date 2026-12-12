"use strict";
/**
 * ps-toolkit - framework-free helpers for Adobe Photoshop UXP plugins.
 * @module ps-toolkit
 */

// composition root
const { createToolkit } = require("./createToolkit.js");

// core
const { createHost } = require("./core/host.js");
const { createModal } = require("./core/modal.js");
const { Emitter } = require("./core/emitter.js");
const { createLogger, LogLevel, consoleSink, domSink, silentLogger } = require("./core/logger.js");
const { sandbox, sandboxSync, safeEval } = require("./core/sandbox.js");
const {
  randomName,
  mapRange,
  hexToRgb,
  sleep,
  withTimeout,
  tryCatch,
  tryCatchAsync,
  bytesToBase64,
  nextIndex,
  findNested,
} = require("./core/utils.js");

// photoshop modules (factories + pure helpers/constants)
const { createHistory } = require("./photoshop/history.js");
const { createLayers } = require("./photoshop/layers.js");
const { createSelection } = require("./photoshop/selection.js");
const { createAdjustments, ADJUSTMENT_TYPES } = require("./photoshop/adjustments.js");
const { createAlign, AlignMode } = require("./photoshop/align.js");
const { createSmartObjects } = require("./photoshop/smartObjects.js");
const { createDocuments } = require("./photoshop/documents.js");
const {
  createCameraRaw,
  buildCameraRawDescriptor,
  parseCameraRawDescriptor,
  CAMERA_RAW_FILTER,
  DEFAULT_CAMERA_RAW,
} = require("./photoshop/cameraRaw.js");
const { createGradient, buildTriColorDescriptor } = require("./photoshop/gradient.js");
const { createText, TextAlign, DEFAULT_TEXT_LAYER_NAME } = require("./photoshop/text.js");
const { createTemplates } = require("./photoshop/templates.js");
const { createImaging } = require("./photoshop/imaging.js");

// storage / network / scripting
const { createFolderStore, createMemoryStore } = require("./storage/folders.js");
const { ReconnectingSocket } = require("./network/socket.js");
const { ComfyUIClient } = require("./network/comfyui.js");
const { buildFaceRestoreWorkflow } = require("./network/workflows.js");
const { createScriptRunner } = require("./scripting/runner.js");

// registry + data
const { createRegistry, flattenCommands } = require("./registry.js");
const {
  UNI_SANS_METRICS,
  ANTON_METRICS,
  createFontHeightLookup,
  uniSansHeight,
  antonHeight,
} = require("./data/fontMetrics.js");

module.exports = {
  createToolkit,
  createHost,
  createModal,
  Emitter,
  createLogger,
  LogLevel,
  consoleSink,
  domSink,
  silentLogger,
  sandbox,
  sandboxSync,
  safeEval,
  randomName,
  mapRange,
  hexToRgb,
  sleep,
  withTimeout,
  tryCatch,
  tryCatchAsync,
  bytesToBase64,
  nextIndex,
  findNested,
  createHistory,
  createLayers,
  createSelection,
  createAdjustments,
  ADJUSTMENT_TYPES,
  createAlign,
  AlignMode,
  createSmartObjects,
  createDocuments,
  createCameraRaw,
  buildCameraRawDescriptor,
  parseCameraRawDescriptor,
  CAMERA_RAW_FILTER,
  DEFAULT_CAMERA_RAW,
  createGradient,
  buildTriColorDescriptor,
  createText,
  TextAlign,
  DEFAULT_TEXT_LAYER_NAME,
  createTemplates,
  createImaging,
  createFolderStore,
  createMemoryStore,
  ReconnectingSocket,
  ComfyUIClient,
  buildFaceRestoreWorkflow,
  createScriptRunner,
  createRegistry,
  flattenCommands,
  UNI_SANS_METRICS,
  ANTON_METRICS,
  createFontHeightLookup,
  uniSansHeight,
  antonHeight,
};
