//! A game with 3D physics on threads in a page: the threaded player a cross-origin isolated
//! page loads, and the plain one any other plays (`docs/web-page.md`, "Threads").

use super::browser::*;
use super::driven::{native, Driven};
use super::same_picture_three_ways;

/// A threaded player's memory is shared with its threads, and grows on whichever thread
/// asks: a physics job's allocation may grow it on a worker, and the player's own view of
/// it (`Module["HEAPU8"]`) then ends short of what the engine puts past it. Here a worker
/// grows the memory by 64 MiB (as a job's allocation would), and the page then hands the
/// engine a 48 MiB file, which the engine puts into the part grown on the worker: the page
/// writes it through a view of the memory as it is now (`playerHeap`), and the game plays
/// on. Through the player's own view, the write fails past its end. The page drives the
/// game from before it reads the memory's size: on its own clock the game's first steps
/// grow the memory too (from 103 MB to the 287 MB its pile of things plays in, from then
/// on unchanged), and on a busy machine they fell between the two readings.
#[test]
fn memory_grown_on_a_worker_is_written_through_by_the_page() {
    let test = "memory_grown_on_a_worker_is_written_through_by_the_page";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_threads_memory");
    let out = folder.join("site");
    let game = fixture("space").join("threads.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    let mut page = Driven::open(port, "gpu", "640x360", folder.join("chrome"));
    let said = page.run(
        "frost.drive(true); const before = frost.memory.buffer.byteLength, view = Module.HEAPU8.length; \
         const worker = new Worker(URL.createObjectURL(new Blob([\"onmessage = (e) => { e.data.grow(1024); postMessage(0); };\"]))); \
         await new Promise((done) => { worker.onmessage = done; worker.postMessage(frost.memory); }); \
         const grown = frost.memory.buffer.byteLength; \
         frost.file(\"grown.bin\", new Uint8Array(48 << 20).fill(7)); \
         return { folder: frost.folder, before, view, grown, step: frost.seek(60).step };",
    );
    println!("{said}");
    assert_eq!(
        said["folder"],
        serde_json::json!("gpu-threads"),
        "the isolated page plays the threaded player"
    );
    let (before, view, grown) =
        (said["before"].as_u64().unwrap(), said["view"].as_u64().unwrap(), said["grown"].as_u64().unwrap());
    assert_eq!(grown, before + 1024 * 65536, "the worker grew the shared memory");
    assert!(view <= before, "the player's own view was made before the worker grew it");
    assert_eq!(said["step"], serde_json::json!(60), "the game plays on after the file");
}

/// The 3D physics fixture's pit with 1,296 things and its physics on four worker threads
/// (`fixtures/space/threads.toml`): the pages these tests serve are cross-origin isolated,
/// so each browser plays the threaded player, whose jobs go to the page's threads, and the
/// game comes to the native checksum and picture, which are those on one thread.
#[test]
fn a_pile_on_four_worker_threads_ends_the_same_natively_and_in_both_threaded_web_builds() {
    if !web_allowed("a_pile_on_four_worker_threads_ends_the_same_natively_and_in_both_threaded_web_builds") {
        return;
    }
    same_picture_three_ways("space/threads.toml", 300, (640, 360), &["game/threads.luau"]);
}

/// The same export on a page whose host sends no isolating headers: the page plays the
/// plain player (no shared memory), and the game comes to the checksum the threaded player
/// comes to on an isolated page, which is the native one: only slower.
#[test]
fn a_page_that_is_not_isolated_plays_the_plain_player_to_the_same_checksum() {
    let test = "a_page_that_is_not_isolated_plays_the_plain_player_to_the_same_checksum";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_threads_plain");
    let out = folder.join("site");
    let game = fixture("space").join("threads.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (world, _) = native(&game, 120);
    for (isolated, folder_wanted) in [(false, "gpu"), (true, "gpu-threads")] {
        let (port, _reports) = serve_isolated(out.clone(), isolated);
        let mut page = Driven::open(port, "gpu", "640x360", folder.join(format!("chrome-{isolated}")));
        let said = page
            .run("return { folder: frost.folder, shared: !!frost.memory, sum: frost.seek(120).checksum };");
        println!("{said}");
        assert_eq!(said["folder"], serde_json::json!(folder_wanted), "isolated: {isolated}");
        assert_eq!(said["shared"], serde_json::json!(isolated), "a shared memory only when isolated");
        assert_eq!(said["sum"], serde_json::json!(world), "isolated: {isolated}: the native checksum");
    }
}
