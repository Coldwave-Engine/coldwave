// node demos/sprites/page.mjs EXPORT BACKEND CHROME: an exported page played by one player
// (`gpu` or `gl`) in headless Chrome with a profile of its own in a temporary folder, its
// canvas 960 by 540 at one pixel a point; printed as JSON, the page's own frame times
// (`frost.timings()`: from one shown frame to the next) over 10 seconds after 5 to settle.
// How scripts/frame_times plays a page, at the scene's own size. Needs node 22 or later.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";

const [root, backend, chrome] = [resolve(process.argv[2]), process.argv[3], process.argv[4]];
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer((request, response) => {
  const file = join(root, decodeURIComponent(new URL(request.url, "http://x").pathname));
  if (!file.startsWith(root) || !existsSync(file) || statSync(file).isDirectory()) { response.writeHead(404).end(); return; }
  response.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream",
    "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" }).end(readFileSync(file));
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const profile = mkdtempSync(join(tmpdir(), "sprites-page-"));
const browser = spawn(chrome, ["--headless=new", "--no-first-run", "--no-default-browser-check", "--disable-extensions",
  "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"], { stdio: "ignore" });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let code = 0;
try {
  let port = "";
  for (let i = 0; i < 200 && !port; i++) {
    await wait(50);
    try { port = readFileSync(join(profile, "DevToolsActivePort"), "utf8").split("\n")[0]; } catch {}
  }
  if (!port) throw new Error("Chrome did not start");
  const target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page");
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, failed) => { socket.onopen = done; socket.onerror = failed; });
  let next = 0;
  const waiting = new Map(), lines = [];
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.id && waiting.has(message.id)) { waiting.get(message.id)(message); waiting.delete(message.id); }
    if (message.method === "Runtime.consoleAPICalled") lines.push(message.params.args.map((a) => a.value ?? "").join(" "));
  };
  const send = (method, params = {}) => new Promise((done) => {
    const id = ++next;
    waiting.set(id, done);
    socket.send(JSON.stringify({ id, method, params }));
  });
  const run = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 960, height: 540, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/index.html?backend=${backend}&splash=0&size=960x540` });
  for (const until = Date.now() + 120000; Date.now() < until;) {
    if (await run("!!(window.frost && frost.started)")) break;
    await wait(250);
  }
  if (!(await run("!!(window.frost && frost.started)"))) throw new Error("the game did not start: " + lines.slice(-3).join(" | "));
  await wait(5000);
  await run("frost.profile(true, 100000)");
  await wait(10000);
  const timed = await run(`(() => { const t = frost.timings(); frost.profile(false);
    return { backend: frost.backend, frames: t.frames, p50: t.gap_ms.median, p99: t.gap_ms.p99, fps: t.fps }; })()`);
  if (timed.backend !== backend) {
    throw new Error(`asked for ${backend}, the page drew with ${timed.backend}`);
  }
  console.log(JSON.stringify(timed));
} catch (error) {
  console.error(error.message);
  code = 1;
} finally {
  browser.kill();
  server.close();
  try { rmSync(profile, { recursive: true, force: true }); } catch {}
}
process.exit(code);
