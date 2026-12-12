"use strict";
/** Mock Photoshop + UXP modules that record every batchPlay call. */
function createMockPhotoshop({ batchPlayResults = [] } = {}) {
  const calls = [];
  const queue = [...batchPlayResults];
  const doc = {
    id: 1,
    title: "Untitled-1",
    width: 1280,
    height: 720,
    layers: [],
    activeLayers: [],
    guides: { added: [], removeAll() { this.added = []; }, add(d, p) { this.added.push([d, p]); } },
  };
  const photoshop = {
    app: { activeDocument: doc },
    action: {
      batchPlay: async (descriptors) => {
        calls.push(...descriptors);
        return queue.length ? queue.shift() : descriptors.map(() => ({}));
      },
    },
    core: {
      modalCalls: [],
      executeAsModal: async function (fn, opts) {
        photoshop.core.modalCalls.push(opts.commandName);
        return fn({ hostControl: { suspendHistory: async () => 1, resumeHistory: async () => {} } }, {});
      },
    },
    constants: { AnchorPosition: { MIDDLECENTER: "mc" }, Direction: { HORIZONTAL: "h" } },
  };
  return { photoshop, doc, calls };
}

function layer(props) {
  return {
    kind: "pixel",
    layers: undefined,
    boundsNoEffects: { top: 0, left: 0, bottom: 10, right: 10 },
    translate: async function (dx, dy) {
      this.boundsNoEffects.top += dy; this.boundsNoEffects.bottom += dy;
      this.boundsNoEffects.left += dx; this.boundsNoEffects.right += dx;
    },
    scale: async function () {},
    ...props,
  };
}

module.exports = {
  createMockPhotoshop,
  layer,
};
