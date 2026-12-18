// ui/menu.tsx
import { useState } from "preact/hooks";
import { scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120px] h-[18px] bg-ink text-paper focus:bg-accent focus:text-ink active:bg-paper";
const SLIDER = "w-[60px] h-[8px] bg-panel accent-accent focus:bg-paper";
const NAME = "w-[40px] text-left text-paper";

export default function Menu() {
  const [settings, setSettings] = useState(false);
  const [music, setMusic] = useField("settings", Settings.music);
  const [sound, setSound] = useField("settings", Settings.sound);
  const [shake, setShake] = useField("settings", Settings.shake);
  return (
    <div className="absolute inset-0 bg-panel">
      <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2">
        <h1 className="text-accent text-lg">LANTERN ROAD</h1>
        <button id="play" autoFocus className={BUTTON} onClick={() => scene.load("level1.toml")}>
          PLAY
        </button>
        <button id="settings" className={BUTTON} onClick={() => setSettings(true)}>
          SETTINGS
        </button>
      </div>
      <dialog open={settings} onCancel={() => setSettings(false)}
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-ink">
        <label className="gap-2">
          <span className={NAME}>MUSIC</span>
          <input type="range" autoFocus min={0} max={1} step={0.1} value={music}
                 className={SLIDER}
                 onChange={e => setMusic(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className={NAME}>SOUND</span>
          <input type="range" min={0} max={1} step={0.1} value={sound}
                 className={SLIDER}
                 onChange={e => setSound(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className={NAME}>SHAKE</span>
          <input type="checkbox" checked={shake}
                 className="w-[8px] h-[8px] bg-panel accent-good focus:bg-paper"
                 onChange={e => setShake(e.currentTarget.checked)} />
        </label>
        <button className={BUTTON} onClick={() => setSettings(false)}>BACK</button>
      </dialog>
    </div>
  );
}
