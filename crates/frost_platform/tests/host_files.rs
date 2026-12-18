//! The page's actual file reader and live reload handler, exercised without a window.

#[test]
fn the_page_reads_one_file_and_reload_changes_the_backing_copy_too() {
    let page = include_str!("../src/web/index.html");
    let start = page.find("  frost.readFile = function").unwrap();
    let end = page[start..].find("  // Time:").unwrap() + start;
    let code = format!(
        r#"
const assert = require('node:assert/strict');
const frost = {{}};
const names = ['game.toml', 'art/a.png'];
const files = [new TextEncoder().encode('old').buffer, new Uint8Array([1, 2, 3]).buffer];
const Module = {{ HEAPU8: new Uint8Array(256) }};
// The page's view of the player's memory as it is now: the player's own, as for a plain player.
function playerHeap() {{ return Module.HEAPU8; }}
const delivered = [];
function hand(name, bytes) {{ delivered.push([name, Array.from(bytes)]); }}
{reader}
function read(name) {{
    const bytes = new TextEncoder().encode(name);
    Module.HEAPU8.set(bytes, 16);
    frost.readFile(16, bytes.length);
}}
assert.equal(delivered.length, 0);
read('art/a.png');
assert.deepEqual(delivered.pop(), ['art/a.png', [1, 2, 3]]);
read('missing');
assert.equal(delivered.length, 0);
frost.file('game.toml', 'new');
assert.deepEqual(delivered.pop(), ['game.toml', [110, 101, 119]]);
read('game.toml');
assert.deepEqual(delivered.pop(), ['game.toml', [110, 101, 119]]);
frost.file('added.luau', 'ok');
delivered.pop();
read('added.luau');
assert.deepEqual(delivered.pop(), ['added.luau', [111, 107]]);
assert.deepEqual(Array.from(new Uint8Array(files[1])), [1, 2, 3]);
"#,
        reader = &page[start..end]
    );
    let output = match std::process::Command::new("node").arg("-e").arg(code).output() {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("SKIPPED host file test: node is not installed");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}
