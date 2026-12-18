// ui/menu.tsx
import { useState } from "preact/hooks";
import { scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120] h-[18] rounded-md bg-raised text-paper focus:bg-accent focus:text-ink active:bg-paper";

export default function Menu() {
  const [settings, setSettings] = useState(false);
  const [music, setMusic] = useField("settings", Settings.music);
  const [shake, setShake] = useField("settings", Settings.shake);
  return (
    <div className="absolute inset-0 bg-panel">
      <div hidden={settings} className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2">
        <h1 className="font-title text-accent">Ice Run</h1>
        <button id="play" autoFocus className={BUTTON} onClick={() => scene.load("level1.toml")}>
          Play
        </button>
        <button id="settings" className={BUTTON} onClick={() => setSettings(true)}>
          Settings
        </button>
      </div>
      <dialog open={settings} onCancel={() => setSettings(false)}
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-ink rounded-lg border border-raised shadow-xl backdrop:bg-black/70">
        <h2 className="text-accent">Settings</h2>
        <label className="gap-2">
          <span className="w-[40] text-left text-paper">Music</span>
          <input type="range" autoFocus min={0} max={1} step={0.1} value={music}
                 className="w-[60] h-[8] bg-raised accent-accent focus:bg-paper"
                 onChange={e => setMusic(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className="w-[40] text-left text-paper">Shake</span>
          <input type="checkbox" checked={shake}
                 className="w-[8] h-[8] bg-raised accent-good focus:bg-paper"
                 onChange={e => setShake(e.currentTarget.checked)} />
        </label>
        <button className={BUTTON} onClick={() => setSettings(false)}>Back</button>
      </dialog>
    </div>
  );
}
