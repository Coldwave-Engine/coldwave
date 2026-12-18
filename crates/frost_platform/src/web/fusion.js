// The game's module shares the player's memory, whose first 64 KiB the linker reserves.
// Instantiate before main can load descriptions or initialize state. Neither backend
// has a different script path. Rebuild the view after memory growth.
//
// A module that asks the engine brings in more than the memory: the page of such a game
// has `fusion-engine.js` here, which makes `brought` what the module is given.
  frost.loadFusion = async function (player) {
    var memory = Object.values(player.exports).find(function (value) { return value instanceof WebAssembly.Memory; });
    if (!memory) throw new Error("Fusion: the player did not export its memory; export again");
    var view, begun = null, brought = { env: { memory: memory } };__FUSION_ENGINE__
    // A module whose loops are cut into chunks: the page runs them on its one thread.
    brought.env.chunks = function (which, count) { for (var k = 0; k < count; k++) door.frost_chunk(which, k, 0); };
    var made = await WebAssembly.instantiate(files[names.indexOf("compiled.wasm")], brought);
    var door = made.instance.exports;
    if (!door.frost_count || !door.frost_fresh || !door.frost_step || !door.frost_stopped) throw new Error("Fusion: the module has no script door; export again");
    frost.fusion = function (at) {
      if (!view || view.buffer !== memory.buffer) view = new DataView(memory.buffer);
      var operation = view.getUint32(at + 24, true), answer = 1;
      try {
        if (operation === 0) answer = door.frost_count();
        if (operation === 1) answer = door.frost_fresh(view.getUint32(at, true), view.getUint32(at + 12, true));
        if (operation === 2) { if (begun) begun(); answer = door.frost_step(at); }
      } catch (error) {
        if (!(error instanceof WebAssembly.RuntimeError)) throw error;
        answer = -(door.frost_stopped() || 1);
      }
      view.setInt32(at + 28, answer, true);
    };
  };
