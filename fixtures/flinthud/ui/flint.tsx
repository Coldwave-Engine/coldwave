// ui/flint.tsx: Flint's whole interface. It reads the `Round` the game writes each step
// and hears `fired`, `hit` and `dry`; it sends `go`, `restart` and `menu` from its menus.
import { useEffect, useState } from "preact/hooks";
import { send, useActions, useEvent, useField, useFocused, useFrame, useKeys, usePress } from "frost";
import { Round } from "frost/components";
import "./theme.css";

const SLOTS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
const WAVE_SLOTS = [1, 2, 3, 4, 5, 6];
const LABEL = "font-label text-mist text-shadow-sm";
const NUMBER = "font-num text-paper text-shadow-sm";

function clock(seconds: number) {
  const whole = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

// The front: the range behind everything, darkened from the menu's side, a heavy title,
// tabs changed with the shoulders, picture cards of the drills, rows, a footer of keys.
const TABS = ["PLAY", "CONTROLS", "SETTINGS", "RECORDS"];

// A key's name as its cap shows it: `Enter` ENTER, `PadA` A, `Escape` ESC.
function cap(key: string) {
  const bare = key.startsWith("Pad") ? key.slice(3) : key;
  return bare === "Escape" ? "ESC" : bare.toUpperCase();
}

function Cap(props: { label: string }) {
  return (
    <div className="flex flex-row items-center px-2 h-[18] rounded-sm border border-paper/40 bg-ink">
      <span className="font-label text-paper">{props.label}</span>
    </div>
  );
}

function Card(props: { id: string; title: string; line: string; src: string; big: boolean; soon: boolean; focused: string; shown: boolean }) {
  const lit = props.focused === props.id;
  return (
    <div className={`absolute inset-0 transition duration-150 ease-out ${lit ? "-translate-y-1" : "translate-y-0"} ${props.shown ? "opacity-100" : "opacity-0"}`}>
      <img src={props.src} className="absolute inset-0 object-cover rounded-sm" />
      <div className="absolute inset-x-0 bottom-0 h-[150] rounded-b-sm bg-gradient-to-t from-black/90 to-black/0" />
      <div className={`absolute inset-0 rounded-sm bg-black/0 border ${lit ? "border-paper/70" : "border-paper/15"}`} />
      <div className={`absolute left-0 top-0 w-[3] h-full bg-warn ${lit ? "opacity-100" : "opacity-0"}`} />
      <span className={`absolute left-5 bottom-[38] font-card ${props.big ? "text-lg" : "text-base"} text-paper text-shadow-sm`}>{props.title}</span>
      <span className="absolute left-5 bottom-4 font-label text-mist">{props.line}</span>
      <span hidden={!props.soon} className="absolute right-4 top-4 font-label text-mist">SOON</span>
      <button id={props.id} autoFocus className="absolute inset-0" onClick={() => send(props.soon ? "soon" : "go")} />
    </div>
  );
}

function Row(props: { id: string; label: string; focused: string }) {
  const lit = props.focused === props.id;
  return (
    <div className="absolute inset-0">
      <div className={`absolute inset-0 rounded-sm bg-ink border ${lit ? "border-paper/40" : "border-paper/10"}`} />
      <div className={`absolute left-0 top-0 w-[3] h-full bg-warn ${lit ? "opacity-100" : "opacity-0"}`} />
      <span className={`absolute left-4 top-1/2 -translate-y-1/2 font-card text-base transition duration-150 ease-out ${lit ? "text-paper translate-x-1" : "text-mist translate-x-0"}`}>{props.label}</span>
    </div>
  );
}

// What each action does, in words a player reads; the keys come from the game.
const DOES = [
  { action: "fire", does: "FIRE" }, { action: "reload", does: "RELOAD" }, { action: "pause", does: "PAUSE" },
  { action: "start", does: "SELECT" }, { action: "ui_prev", does: "PREVIOUS TAB" }, { action: "ui_next", does: "NEXT TAB" },
];

function words(action: string) {
  const i = DOES.findIndex(d => d.action === action);
  return i >= 0 ? DOES[i].does : action.toUpperCase();
}

// The game's actions and their keys for the device used last, read from the game.
function Controls() {
  const actions = useActions();
  const shown = actions.filter(a => a.keys.length > 0 && !a.action.startsWith("point"));
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";
  return (
    <div className={`flex flex-col gap-1 p-5 rounded-md bg-black/40 backdrop-blur-md border-t-white/10 ${narrow ? "w-[256]" : "w-[400]"}`}>
      <span className="font-card text-base text-paper">CONTROLS</span>
      <div className="w-full h-[1] bg-paper/15" />
      {shown.map(a => (
        <div key={a.action} className="flex flex-row items-center justify-between h-[30] w-full">
          <span className="font-label text-mist">{words(a.action)}</span>
          <span className="w-[120] text-right font-label text-paper">{a.keys.map(k => cap(k)).join("  ·  ")}</span>
        </div>
      ))}
    </div>
  );
}

function Settings() {
  const [look, setLook] = useState(0.5);
  const [sound, setSound] = useState(0.8);
  const [fov, setFov] = useState(0.4);
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";
  const slider = narrow ? "w-[90] h-[4] rounded-full bg-paper/15 accent-paper" : "w-[180] h-[4] rounded-full bg-paper/15 accent-paper";
  return (
    <div className={`flex flex-col gap-3 p-5 rounded-md bg-black/40 backdrop-blur-md border-t-white/10 ${narrow ? "w-[256]" : "w-[400]"}`}>
      <span className="font-card text-base text-paper">SETTINGS</span>
      <div className="w-full h-[1] bg-paper/15" />
      <div className="flex flex-row items-center justify-between w-full">
        <span className="font-label text-mist">LOOK SENSITIVITY</span>
        <input type="range" min={0} max={1} step={0.05} value={look} onChange={v => setLook(v)} className={slider} />
      </div>
      <div className="flex flex-row items-center justify-between w-full">
        <span className="font-label text-mist">SOUND</span>
        <input type="range" min={0} max={1} step={0.05} value={sound} onChange={v => setSound(v)} className={slider} />
      </div>
      <div className="flex flex-row items-center justify-between w-full">
        <span className="font-label text-mist">FIELD OF VIEW</span>
        <input type="range" min={0} max={1} step={0.05} value={fov} onChange={v => setFov(v)} className={slider} />
      </div>
    </div>
  );
}

function Footer() {
  const select = useKeys("start");
  const back = useKeys("pause");
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";
  return (
    <div className="absolute inset-x-0 bottom-0 h-[40]">
      <div className="absolute inset-0 bg-black/60" />
      <div className="absolute inset-x-0 top-0 h-[1] bg-paper/10" />
      <div className={`absolute top-1/2 -translate-y-1/2 flex flex-row items-center gap-3 ${narrow ? "left-6" : "left-12"}`}>
        <Cap label={cap(select.length > 0 ? select[0] : "Enter")} />
        <span className="font-label text-mist">SELECT</span>
        <Cap label={cap(back.length > 0 ? back[0] : "Escape")} />
        <span className="font-label text-mist">BACK</span>
      </div>
      <span hidden={narrow} className="absolute right-12 top-1/2 -translate-y-1/2 font-label text-dim">FLINT 0.5</span>
    </div>
  );
}

function Front(props: { best: number; last: number; round: number }) {
  const [tab, setTab] = useState(0);
  const [entered, setEntered] = useState(0);
  const [drift, setDrift] = useState(false);
  const focused = useFocused();
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";
  const wide = frame.width >= 900;
  const prev = useKeys("ui_prev");
  const next = useKeys("ui_next");
  usePress("ui_prev", () => setTab(t => Math.max(0, t - 1)));
  usePress("ui_next", () => setTab(t => Math.min(TABS.length - 1, t + 1)));
  usePress("pause", () => setTab(0));
  useEffect(() => {
    if (entered >= 8) {
      return;
    }
    const id = setTimeout(() => setEntered(n => n + 1), 90);
    return () => clearTimeout(id);
  }, [entered]);
  useEffect(() => {
    const id = setTimeout(() => setDrift(d => !d), 9000);
    return () => clearTimeout(id);
  }, [drift]);
  const medal = 500;
  const toward = props.best % medal;
  return (
    <div className="absolute inset-0">
      <div className="absolute inset-0 bg-gradient-to-r from-black/85 via-black/55 to-black/0" />
      <img src="art/light.png" className={`absolute left-[380] top-[40] w-[300] h-[300] opacity-20 mix-blend-plus-lighter transition duration-[9000] ease-in-out ${drift ? "translate-x-16 translate-y-6" : "translate-x-0 translate-y-0"}`} />
      <img src="art/light.png" className={`absolute left-[700] top-[300] w-[220] h-[220] opacity-15 mix-blend-plus-lighter transition duration-[9000] ease-in-out ${drift ? "-translate-x-12 -translate-y-4" : "translate-x-0 translate-y-0"}`} />
      <img src="art/light.png" className={`absolute left-[120] top-[330] w-[180] h-[180] opacity-15 mix-blend-plus-lighter transition duration-[9000] ease-in-out ${drift ? "translate-x-10" : "-translate-x-6"}`} />
      <div className="absolute inset-x-0 top-0 h-[150] bg-gradient-to-b from-black/70 to-black/0" />
      <div className="absolute inset-x-0 bottom-0 h-[160] bg-gradient-to-t from-black/80 to-black/0" />
      <div className={`absolute flex flex-col items-start gap-1 transition duration-500 ease-out ${narrow ? "left-6 top-8" : "left-12 top-10"} ${entered > 0 ? "opacity-100 translate-x-0" : "opacity-0 -translate-x-4"}`}>
        <span className="font-heading text-paper text-shadow-sm">FLINT</span>
        <span className="font-label text-mist">{`TARGET RANGE · ${props.round} SECONDS`}</span>
      </div>
      <div hidden={narrow} className={`absolute right-12 top-12 flex flex-col items-end gap-1 transition duration-500 ease-out ${entered > 1 ? "opacity-100 translate-x-0" : "opacity-0 -translate-x-4"}`}>
        <span className="font-label text-mist">PERSONAL BEST</span>
        <span className="font-num text-paper">{props.best}</span>
        <progress value={toward} max={medal} className="w-[170] h-[2] bg-paper/15 accent-warn" />
        <span className="font-label text-dim">{`LAST ACCURACY ${props.last}%   NEXT MEDAL ${props.best - toward + medal}`}</span>
      </div>
      <div hidden={narrow} className={`absolute left-12 top-[168] flex flex-row items-center gap-6 transition duration-500 ease-out ${entered > 2 ? "opacity-100 translate-x-0" : "opacity-0 -translate-x-4"}`}>
        <div className="flex flex-col items-center gap-1">
          <Cap label={cap(prev.length > 0 ? prev[0] : "Q")} />
          <div className="w-[2] h-[2] bg-ink opacity-0" />
        </div>
        {TABS.map((name, i) => (
          <div key={name} className="flex flex-col items-center gap-1">
            <span className={`font-card text-base ${tab === i ? "text-paper" : "text-dim"}`}>{name}</span>
            <div className={`w-[48] h-[2] bg-warn ${tab === i ? "opacity-100" : "opacity-0"}`} />
          </div>
        ))}
        <div className="flex flex-col items-center gap-1">
          <Cap label={cap(next.length > 0 ? next[0] : "E")} />
          <div className="w-[2] h-[2] bg-ink opacity-0" />
        </div>
      </div>
      <div className={`absolute h-[1] bg-paper/15 ${narrow ? "left-6 right-6 top-[146]" : wide ? "left-12 right-[260] top-[210]" : "left-12 right-12 top-[210]"}`} />
      <div hidden={tab !== 1} className={`absolute ${narrow ? "left-6 top-[160]" : "left-12 top-[228]"}`}>
        <Controls />
      </div>
      <div hidden={tab !== 2} className={`absolute ${narrow ? "left-6 top-[160]" : "left-12 top-[228]"}`}>
        <Settings />
      </div>
      <div hidden={tab !== 3} className={`absolute flex flex-row gap-8 ${narrow ? "left-6 top-[160]" : "left-12 top-[228]"}`}>
        <div className="flex flex-col">
          <span className="font-label text-mist">PERSONAL BEST</span>
          <span className="font-num text-paper">{props.best}</span>
        </div>
        <div className="w-[1] h-[60] bg-paper/15" />
        <div className="flex flex-col">
          <span className="font-label text-mist">LAST ACCURACY</span>
          <span className="font-num text-paper">{`${props.last}%`}</span>
        </div>
      </div>
      <div hidden={tab !== 0} className="absolute inset-0">
        <div className={`absolute ${wide ? "left-12 top-[228] w-[440] h-[250]" : narrow ? "left-6 top-[160] w-[256] h-[144]" : "left-12 top-[228] w-[400] h-[228]"}`}>
          <Card id="range" title="TARGET RANGE" line={`THREE WAVES · ${props.round} SECONDS · ONE PISTOL`} src="art/range.png" big={true} soon={false} focused={focused} shown={entered > 3} />
        </div>
        <div hidden={narrow} className={`absolute top-[228] ${wide ? "left-[504] w-[222] h-[119]" : "left-[464] w-[208] h-[106]"}`}>
          <Card id="practice" title="FREE PRACTICE" line="NO CLOCK · THE SAME YARD" src="art/practice.png" big={false} soon={true} focused={focused} shown={entered > 4} />
        </div>
        <div hidden={narrow} className={`absolute ${wide ? "left-[504] top-[359] w-[222] h-[119]" : "left-[464] top-[350] w-[208] h-[106]"}`}>
          <Card id="moving" title="MOVING TARGETS" line="THE MANNEQUIN WALKS" src="art/mannequin.png" big={false} soon={true} focused={focused} shown={entered > 5} />
        </div>
        <div hidden={!narrow} className={`absolute flex flex-col gap-2 transition ${narrow ? "left-6 top-[318] w-[256]" : "right-12 top-[228] w-[170]"} duration-500 ease-out ${entered > 6 ? "opacity-100 translate-x-0" : "opacity-0 -translate-x-4"}`}>
          <div className={rowBox}>
            <Row id="quick" label="QUICK START" focused={focused} />
            <button id="quick" autoFocus className="absolute inset-0" onClick={() => send("go")} />
          </div>
          <div className={rowBox}>
            <Row id="controls" label="CONTROLS" focused={focused} />
            <button id="controls" className="absolute inset-0" onClick={() => setTab(1)} />
          </div>
          <div className={rowBox}>
            <Row id="settings" label="SETTINGS" focused={focused} />
            <button id="settings" className="absolute inset-0" onClick={() => setTab(2)} />
          </div>
        </div>
      </div>
      <Footer />
    </div>
  );
}

// The pause: the same left menu over the game held still, a panel at the right.
function Paused(props: { score: number; left: number }) {
  const [panel, setPanel] = useState("");
  usePress("pause", () => setPanel(""));
  const focused = useFocused();
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";

  return (
    <div className="absolute inset-0">
      <div className="absolute inset-0 bg-gradient-to-r from-black/60 to-black/0" />
      <div hidden={narrow} className="absolute left-8 top-[212] w-[202] h-[234] rounded-md bg-black/40 backdrop-blur-md border-t-white/10" />
      <div className={`absolute flex flex-col items-start gap-1 ${narrow ? "left-6 top-8" : "left-12 top-10"}`}>
        <span className="font-heading text-paper text-shadow-sm">PAUSED</span>
        <span className="font-label text-mist">{`SCORE ${props.score}   ·   ${clock(props.left)} LEFT`}</span>
      </div>
      <div hidden={narrow && panel !== ""} className={`absolute flex flex-col gap-2 ${narrow ? "left-6 top-[160]" : "left-12 top-[228]"}`}>
        <div className={rowBox}>
          <Row id="resume" label="RESUME" focused={focused} />
          <button id="resume" autoFocus className="absolute inset-0" onClick={() => send("go")} />
        </div>
        <div className={rowBox}>
          <Row id="restart" label="RESTART" focused={focused} />
          <button id="restart" className="absolute inset-0" onClick={() => send("restart")} />
        </div>
        <div className={rowBox}>
          <Row id="p-controls" label="CONTROLS" focused={focused} />
          <button id="p-controls" className="absolute inset-0" onClick={() => setPanel("controls")} />
        </div>
        <div className={rowBox}>
          <Row id="p-settings" label="SETTINGS" focused={focused} />
          <button id="p-settings" className="absolute inset-0" onClick={() => setPanel("settings")} />
        </div>
        <div className={rowBox}>
          <Row id="p-menu" label="QUIT TO MENU" focused={focused} />
          <button id="p-menu" className="absolute inset-0" onClick={() => send("menu")} />
        </div>
      </div>
      <div hidden={panel !== "controls"} className={`absolute ${narrow ? "left-6 top-[160] w-[256]" : "right-12 top-[228] w-[400]"}`}>
        <Controls />
      </div>
      <div hidden={panel !== "settings"} className={`absolute ${narrow ? "left-6 top-[160] w-[256]" : "right-12 top-[228] w-[400]"}`}>
        <Settings />
      </div>
      <Footer />
    </div>
  );
}

function Stat(props: { label: string; value: string }) {
  return (
    <div className="w-[150] flex flex-col items-start">
      <span className="font-label text-mist">{props.label}</span>
      <span className="font-num text-paper">{props.value}</span>
    </div>
  );
}

// A number of the results on one line, as a phone shows them.
function Line(props: { label: string; value: string }) {
  return (
    <div className="flex flex-row items-center justify-between w-full h-[52]">
      <span className="font-label text-mist">{props.label}</span>
      <span className="font-num text-paper">{props.value}</span>
    </div>
  );
}

// The end: a results layout. The outcome and the score large at the left, the three
// numbers in a row between hairlines, AGAIN and MENU as the same rows.
function Results(props: { cleared: boolean; score: number; bonus: number; wave: number; waves: number; accuracy: number; hits: number; shots: number }) {
  const focused = useFocused();
  const frame = useFrame();
  const narrow = frame.width < 640;
  const rowBox = narrow ? "w-[256] h-[34]" : "w-[170] h-[34]";
  const first = props.cleared ? "TIME BONUS" : "WAVE";
  const firstValue = props.cleared ? `+${props.bonus}` : `${props.wave} / ${props.waves}`;
  return (
    <div className="absolute inset-0">
      <div className="absolute inset-0 bg-gradient-to-r from-black/70 to-black/10" />
      <div className={`absolute flex flex-col items-start gap-1 ${narrow ? "left-6 top-8" : "left-12 top-10"}`}>
        <span hidden={narrow} className="font-heading text-paper text-shadow-sm">{props.cleared ? "ALL CLEAR" : "TIME UP"}</span>
        <span hidden={!narrow} className="font-card text-lg text-paper text-shadow-sm">{props.cleared ? "ALL CLEAR" : "TIME UP"}</span>
        <span className="font-label text-mist">{props.cleared ? "EVERY TARGET DOWN" : `STOPPED IN WAVE ${props.wave} OF ${props.waves}`}</span>
      </div>
      <div className={`absolute flex flex-col items-start ${narrow ? "left-6 top-[146]" : "left-12 top-[200]"}`}>
        <span className="font-label text-mist">SCORE</span>
        <span hidden={narrow} className="font-display text-paper">{props.score}</span>
        <span hidden={!narrow} className="font-num text-paper">{props.score}</span>
      </div>
      <div hidden={narrow} className="absolute left-8 top-[342] flex flex-row items-center gap-6 px-4 py-3 rounded-md bg-black/40 backdrop-blur-md border-t-white/10">
        <Stat label={first} value={firstValue} />
        <div className="w-[1] h-[48] bg-paper/20" />
        <Stat label="ACCURACY" value={`${props.accuracy}%`} />
        <div className="w-[1] h-[48] bg-paper/20" />
        <Stat label="HITS" value={`${props.hits} / ${props.shots}`} />
      </div>
      <div hidden={!narrow} className="absolute left-6 top-[260] w-[256] flex flex-col">
        <Line label={first} value={firstValue} />
        <Line label="ACCURACY" value={`${props.accuracy}%`} />
        <Line label="HITS" value={`${props.hits} / ${props.shots}`} />
      </div>
      <div className={`absolute flex flex-col gap-2 ${narrow ? "left-6 top-[422] w-[256]" : "right-12 top-[228] w-[170]"}`}>
        <div className={rowBox}>
          <Row id="again" label="AGAIN" focused={focused} />
          <button id="again" autoFocus className="absolute inset-0" onClick={() => send("go")} />
        </div>
        <div className={rowBox}>
          <Row id="menu" label="MENU" focused={focused} />
          <button id="menu" className="absolute inset-0" onClick={() => send("menu")} />
        </div>
      </div>
      <Footer />
    </div>
  );
}

// The score counts up to what it is, a few steps at a time.
function Score(props: { score: number }) {
  const [shown, setShown] = useState(0);
  useEffect(() => {
    if (shown === props.score) {
      return;
    }
    const id = setTimeout(() => setShown(s => s > props.score ? props.score : Math.min(props.score, s + Math.max(1, Math.ceil((props.score - s) / 6)))), 16);
    return () => clearTimeout(id);
  }, [shown, props.score]);
  return (
    <div className="absolute left-[28] top-[22] flex flex-col items-start">
      <span className={LABEL}>SCORE</span>
      <div className="w-[56] h-[1] bg-paper/30" />
      <span className={`${NUMBER} w-[160] text-left`}>{shown}</span>
    </div>
  );
}

function Clock(props: { left: number }) {
  const low = props.left < 10;
  const [blink, setBlink] = useState(false);
  useEffect(() => {
    if (!low) {
      return;
    }
    const id = setTimeout(() => setBlink(b => !b), 400);
    return () => clearTimeout(id);
  }, [low, blink]);
  return (
    <div className="absolute right-[28] top-[22] flex flex-col items-end">
      <span className={low ? "font-label text-warn text-shadow-sm" : LABEL}>{low ? "HURRY" : "TIME"}</span>
      <div className="w-[56] h-[1] bg-paper/30" />
      <span className={`w-[120] text-right font-num text-shadow-sm transition-opacity duration-150 ${low ? (blink ? "text-warn opacity-60" : "text-warn opacity-100") : "text-paper opacity-100"}`}>
        {clock(props.left)}
      </span>
    </div>
  );
}

function Waves(props: { wave: number; waves: number }) {
  const frame = useFrame();
  return (
    <div className={`absolute left-1/2 -translate-x-1/2 flex ${frame.width < 640 ? "top-[120]" : "top-[22]"} flex-col items-center gap-2`}>
      <span className={LABEL}>{`WAVE ${props.wave} OF ${props.waves}`}</span>
      <div className="flex flex-row gap-1">
        {WAVE_SLOTS.map(n => (
          <div key={n} hidden={n > props.waves}
               className={`w-[22] h-[2] ${n < props.wave ? "bg-mist" : (n === props.wave ? "bg-paper" : "bg-line")}`} />
        ))}
      </div>
      <span className="font-label text-dim text-shadow-sm">HIT EVERY TARGET</span>
    </div>
  );
}

// Each hit as a line at the right, the newest on top, older ones fainter, each gone
// after a while.
const RING = [{ points: 100, name: "BULLSEYE" }, { points: 50, name: "INNER" }, { points: 25, name: "RING" }, { points: 10, name: "EDGE" }];

function ring(points: number) {
  const i = RING.findIndex(r => r.points === points);
  return i >= 0 ? RING[i].name : "HIT";
}

function HitLog() {
  const [log, setLog] = useState<Array<{ n: number; points: number }>>([]);
  const [count, setCount] = useState(0);
  useEvent("hit", e => {
    setLog(l => [{ n: count, points: e.value }, ...l].slice(0, 4));
    setCount(c => c + 1);
  });
  useEffect(() => {
    if (log.length === 0) {
      return;
    }
    const id = setTimeout(() => setLog(l => l.slice(0, l.length - 1)), 1400);
    return () => clearTimeout(id);
  }, [log]);
  const frame = useFrame();
  return (
    <div hidden={frame.width < 640} className="absolute right-[28] top-[104] w-[180] flex flex-col items-end gap-1">
      {log.map((hit, i) => (
        <div key={hit.n} className={`flex flex-row items-center gap-2 ${i === 0 ? "opacity-100" : i === 1 ? "opacity-70" : i === 2 ? "opacity-45" : "opacity-25"}`}>
          <span className="w-[80] text-right font-label text-mist text-shadow-sm">{ring(hit.points)}</span>
          <span className="w-[44] text-right font-label text-warn text-shadow-sm">{`+${hit.points}`}</span>
        </div>
      ))}
    </div>
  );
}

// The frame's edges warm and fade as the last seconds run.
function Edges(props: { left: number }) {
  const low = props.left > 0 && props.left < 10;
  const [up, setUp] = useState(false);
  useEffect(() => {
    if (!low) {
      return;
    }
    const id = setTimeout(() => setUp(u => !u), 500);
    return () => clearTimeout(id);
  }, [low, up]);
  return (
    <div hidden={!low} className={`absolute inset-0 transition-opacity duration-500 ease-in-out ${up ? "opacity-100" : "opacity-40"}`}>
      <div className="absolute inset-x-0 top-0 h-[60] bg-gradient-to-b from-warn/25 to-warn/0" />
      <div className="absolute inset-x-0 bottom-0 h-[60] bg-gradient-to-t from-warn/25 to-warn/0" />
      <div className="absolute inset-y-0 left-0 w-[60] bg-gradient-to-r from-warn/25 to-warn/0" />
      <div className="absolute inset-y-0 right-0 w-[60] bg-gradient-to-l from-warn/25 to-warn/0" />
    </div>
  );
}

function Ammo(props: { rounds: number; magazine: number; reloading: number; reload: number }) {
  const reloading = props.reloading > 0;
  return (
    <div className="absolute right-[28] bottom-[22] flex flex-col items-end gap-2">
      <div hidden={reloading} className="flex flex-row items-end gap-1">
        <img src="art/pistol.png" className="w-[60] h-[36] opacity-70" />
        <span className={`w-[64] text-right font-num text-shadow-sm ${props.rounds <= 2 ? "text-warn" : "text-paper"}`}>
          {props.rounds}
        </span>
        <span className="w-[40] text-left font-label text-mist text-shadow-sm">{`/${props.magazine}`}</span>
      </div>
      <div hidden={reloading} className="flex flex-row gap-1">
        {SLOTS.map(n => (
          <div key={n} hidden={n > props.magazine}
               className={`w-[4] h-[14] bg-paper transition-opacity duration-150 ${n <= props.rounds ? "opacity-100" : "opacity-20"}`} />
        ))}
      </div>
      <div hidden={!reloading} className="flex flex-col items-end gap-1">
        <span className="font-label text-mist text-shadow-sm">RELOADING</span>
        <progress value={props.reload - props.reloading} max={props.reload} className="w-[92] h-[2] bg-line accent-paper" />
      </div>
    </div>
  );
}

// Four strokes round the middle, pushed out as a shot kicks; an X and the points on a hit.
function Crosshair(props: { marker: number }) {
  const [kicked, setKicked] = useState(false);
  const [points, setPoints] = useState(0);
  const [pops, setPops] = useState(0);
  const [fresh, setFresh] = useState(false);
  useEvent("fired", () => setKicked(true));
  useEvent("hit", e => { setPoints(e.value); setPops(n => n + 1); setFresh(true); });
  useEffect(() => {
    if (!kicked) {
      return;
    }
    const id = setTimeout(() => setKicked(false), 90);
    return () => clearTimeout(id);
  }, [kicked]);
  useEffect(() => {
    const id = setTimeout(() => setFresh(false), 16);
    return () => clearTimeout(id);
  }, [pops]);
  const hit = props.marker > 0;
  const tick = `absolute transition duration-100 ease-out ${hit ? "bg-warn" : "bg-paper"}`;
  const back = "absolute bg-ink opacity-40 transition duration-100 ease-out";
  return (
    <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 w-[64] h-[64]">
      <div className={`${back} left-1/2 -translate-x-1/2 w-[4] h-[10] ${kicked ? "top-[3]" : "top-[9]"}`} />
      <div className={`${back} left-1/2 -translate-x-1/2 w-[4] h-[10] ${kicked ? "bottom-[3]" : "bottom-[9]"}`} />
      <div className={`${back} top-1/2 -translate-y-1/2 w-[10] h-[4] ${kicked ? "left-[3]" : "left-[9]"}`} />
      <div className={`${back} top-1/2 -translate-y-1/2 w-[10] h-[4] ${kicked ? "right-[3]" : "right-[9]"}`} />
      <div className={`${tick} left-1/2 -translate-x-1/2 w-[2] h-[8] ${kicked ? "top-[4]" : "top-[10]"}`} />
      <div className={`${tick} left-1/2 -translate-x-1/2 w-[2] h-[8] ${kicked ? "bottom-[4]" : "bottom-[10]"}`} />
      <div className={`${tick} top-1/2 -translate-y-1/2 w-[8] h-[2] ${kicked ? "left-[4]" : "left-[10]"}`} />
      <div className={`${tick} top-1/2 -translate-y-1/2 w-[8] h-[2] ${kicked ? "right-[4]" : "right-[10]"}`} />
      <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 w-[2] h-[2] bg-paper" />
      <div className={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 w-[30] h-[30] rotate-45 transition-opacity duration-150 ${hit ? "opacity-100" : "opacity-0"}`}>
        <div className="absolute left-1/2 -translate-x-1/2 top-0 w-[2] h-[8] bg-warn" />
        <div className="absolute left-1/2 -translate-x-1/2 bottom-0 w-[2] h-[8] bg-warn" />
        <div className="absolute top-1/2 -translate-y-1/2 left-0 w-[8] h-[2] bg-warn" />
        <div className="absolute top-1/2 -translate-y-1/2 right-0 w-[8] h-[2] bg-warn" />
      </div>
      <span hidden={pops === 0} className={`absolute left-1/2 -translate-x-1/2 top-[-18] font-label text-warn text-shadow-sm ${fresh ? "opacity-100 translate-y-0" : "opacity-0 -translate-y-6 transition duration-500 ease-out"}`}>
        {`+${points}`}
      </span>
    </div>
  );
}

// A wave's name slides down into place over the yard and fades, above the middle.
function Banner(props: { wave: number; waves: number; up: boolean }) {
  const last = props.wave === props.waves;
  const frame = useFrame();
  return (
    <div className={`absolute left-1/2 -translate-x-1/2 flex flex-col items-center gap-1 transition duration-300 ease-out ${frame.width < 640 ? "top-[184]" : "top-[92]"} ${props.up ? "opacity-100 translate-y-0" : "opacity-0 -translate-y-4"}`}>
      <span className="font-label text-mist text-shadow-sm">{last ? "LAST WAVE" : "NEXT WAVE"}</span>
      <span className="font-num text-paper text-shadow-sm">{`WAVE ${props.wave}`}</span>
      <span hidden={!last} className="font-label text-mist text-shadow-sm">THEY FACE THE WALKWAY</span>
    </div>
  );
}

export default function Flint() {
  const [mode] = useField("round", Round.mode);
  const [score] = useField("round", Round.score);
  const [shots] = useField("round", Round.shots);
  const [hits] = useField("round", Round.hits);
  const [wave] = useField("round", Round.wave);
  const [waves] = useField("round", Round.waves);
  const [between] = useField("round", Round.between);
  const [left] = useField("round", Round.clock);
  const [rounds] = useField("round", Round.rounds);
  const [magazine] = useField("round", Round.magazine);
  const [reloading] = useField("round", Round.reloading);
  const [reload] = useField("round", Round.reload);
  const [marker] = useField("round", Round.marker);
  const [held] = useField("round", Round.held);
  const [bonus] = useField("round", Round.bonus);
  const [cleared] = useField("round", Round.cleared);
  const [best] = useField("round", Round.best);
  const [last] = useField("round", Round.last);
  const [round] = useField("round", Round.round);
  const frame = useFrame();
  const accuracy = shots > 0 ? Math.round(hits / shots * 100) : 0;
  return (
    <div className="absolute inset-0">
      <div hidden={mode !== "play"} className="absolute inset-0">
        {/* A soft scrim at the top and the bottom edge, for words over a bright sky. */}
        <div className="absolute inset-x-0 top-0 h-[130] bg-gradient-to-b from-black/45 to-black/0" />
        <div className="absolute inset-x-0 bottom-0 h-[120] bg-gradient-to-t from-black/45 to-black/0" />
        <Score score={score} />
        <Waves wave={wave} waves={waves} />
        <Edges left={left} />
        <Clock left={left} />
        <HitLog />
        <Ammo rounds={rounds} magazine={magazine} reloading={reloading} reload={reload} />
        <div hidden={mode !== "play"} className="absolute inset-0">
          <Crosshair marker={marker} />
        </div>
        <Banner wave={wave} waves={waves} up={between > 0} />
        <span hidden={held || mode !== "play" || frame.width < 640}
              className="absolute left-1/2 -translate-x-1/2 bottom-8 font-label text-mist text-shadow-sm">
          CLICK TO AIM WITH THE MOUSE
        </span>
      </div>
      <dialog open={mode === "title"} className="absolute inset-0">
        <Front best={best} last={last} round={round} />
      </dialog>
      <dialog open={mode === "paused"} className="absolute inset-0 backdrop:bg-black/35">
        <Paused score={score} left={left} />
      </dialog>
      <dialog open={mode === "over"} className="absolute inset-0 backdrop:bg-black/45">
        <Results cleared={cleared} score={score} bonus={bonus} wave={wave} waves={waves} accuracy={accuracy} hits={hits} shots={shots} />
      </dialog>
    </div>
  );
}
