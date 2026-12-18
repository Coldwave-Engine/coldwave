import { useState } from "preact/hooks";
import { send, scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120px] h-[18px] bg-ink focus:bg-accent active:bg-paper text-paper";

export default function Menu() {
  const [open, setOpen] = useState(true);
  const [panel, setPanel] = useState("main");
  const music = useField("settings", Settings.music);
  const sound = useField("settings", Settings.sound);
  const shake = useField("settings", Settings.shake);
  return (
    <div hidden={!open} className="absolute inset-0 bg-sky">
      <div hidden={panel !== "main"}
           className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
        <h1 className="text-accent text-2xl">LANTERN ROAD</h1>
        <button id="play" autoFocus className={BUTTON}
                onClick={() => { setOpen(false); scene.load("level1"); }}>
          PLAY
        </button>
        <button id="settings" className={BUTTON} onClick={() => setPanel("settings")}>
          SETTINGS
        </button>
      </div>
      <div hidden={panel !== "settings"}
           className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
        <h2 className="text-accent text-lg">SETTINGS</h2>
        <label className="flex flex-row items-center gap-2">
          <span className="text-paper">MUSIC</span>
          <input id="music" type="range" min={0} max={1} step={0.1} value={music}
                 className="w-[70px] h-[10px] bg-ink accent-accent"
                 onChange={e => send("set_music", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="text-paper">SOUND</span>
          <input id="sound" type="range" min={0} max={1} step={0.1} value={sound}
                 className="w-[70px] h-[10px] bg-ink accent-accent"
                 onChange={e => send("set_sound", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="text-paper">SCREEN SHAKE</span>
          <input id="shake" type="checkbox" checked={shake}
                 className="w-[10px] h-[10px] bg-ink accent-good"
                 onChange={e => send("set_shake", e.currentTarget.checked ? 1 : 0)} />
        </label>
        <button id="back" className={BUTTON} onClick={() => setPanel("main")}>
          BACK
        </button>
      </div>
    </div>
  );
}
