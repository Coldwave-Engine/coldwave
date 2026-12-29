// Linked into the WebGL2 player (`--js-library`) in the place of Emscripten's own function.
// WebGL2's clip space begins at -1, every other's at 0, so naga ends each vertex shader by
// doubling the depth and taking `w` off, and the browser puts it on again: what is left was
// rounded at the last digit of `w`, which is metres from some kilometres on, and far things
// showed through each other. A browser that can (`EXT_clip_control`) is told here that the
// space begins at 0, and a depth stays the number it is on every other backend; in one that
// cannot, it is as it was.
addToLibrary({
  emscripten_glShaderSource__deps: ["$GL"],
  emscripten_glShaderSource: function (shader, count, string, length) {
    var text = GL.getSource(shader, count, string, length);
    var parts = text.split("gl_Position.z * 2.0 - gl_Position.w");
    var clip = parts[1] && GLctx.getExtension("EXT_clip_control");
    if (clip) {
      clip["clipControlEXT"](0x8CA1 /* LOWER_LEFT_EXT */, 0x935F /* ZERO_TO_ONE_EXT */);
      text = parts.join("gl_Position.z");
    }
    GLctx.shaderSource(GL.shaders[shader], text);
  },
});
