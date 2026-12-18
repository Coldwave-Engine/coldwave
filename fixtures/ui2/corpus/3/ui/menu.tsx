import { useState } from "preact/hooks";
import { scene, send, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120px] h-[18px] bg-ink focus:bg-accent active:bg-paper text-paper";
const PANEL = "absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel";

export default function Menu() {
  const [open, setOpen] = useState(true);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const music = useField("settings", Settings.music);
  const sound = useField("settings", Settings.sound);
  const shake = useField("settings", Settings.shake);
  return (
    <div className="absolute inset-0">
      <div hidden={!open || settingsOpen} className={PANEL}>
        <h1 className="text-accent text-xl">LANTERN ROAD</h1>
        <button autoFocus className={BUTTON}
                onClick={() => { setOpen(false); scene.load("level1"); }}>
          PLAY
        </button>
        <button className={BUTTON} onClick={() => setSettingsOpen(true)}>
          SETTINGS
        </button>
      </div>
      <dialog open={settingsOpen} aria-modal="true" onCancel={() => setSettingsOpen(false)} className={PANEL}>
        <h2 className="text-accent">SETTINGS</h2>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[60px] text-paper">MUSIC</span>
          <input type="range" min={0} max={1} step={0.1} value={music}
                 className="w-[60px] h-[10px] bg-ink accent-accent"
                 onChange={e => send("set_music", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[60px] text-paper">SOUND</span>
          <input type="range" min={0} max={1} step={0.1} value={sound}
                 className="w-[60px] h-[10px] bg-ink accent-accent"
                 onChange={e => send("set_sound", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[60px] text-paper">SHAKE</span>
          <input type="checkbox" checked={shake} className="w-[10px] h-[10px] bg-ink accent-good"
                 onChange={e => send("set_shake", e.currentTarget.checked)} />
        </label>
        <button className={BUTTON} onClick={() => setSettingsOpen(false)}>BACK</button>
      </dialog>
    </div>
  );
}
