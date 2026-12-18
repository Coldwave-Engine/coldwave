// ui/menu.tsx
import { useState } from "preact/hooks";
import { scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120px] h-[18px] bg-stone text-parchment focus:bg-lamp focus:text-night active:bg-parchment";
const NAME = "w-[44px] text-left text-parchment";
const SLIDER = "w-[70px] h-[8px] bg-stone accent-lamp focus:bg-parchment";

export default function Menu() {
  const [settings, setSettings] = useState(false);
  const [music, setMusic] = useField("settings", Settings.music);
  const [sound, setSound] = useField("settings", Settings.sound);
  const [shake, setShake] = useField("settings", Settings.shake);
  return (
    <div className="absolute inset-0 bg-night">
      <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2">
        <h1 className="text-lamp text-2xl">LANTERN ROAD</h1>
        <button id="play" autoFocus className={BUTTON} onClick={() => scene.load("level1.toml")}>
          PLAY
        </button>
        <button id="settings" className={BUTTON} onClick={() => setSettings(true)}>
          SETTINGS
        </button>
      </div>
      <dialog open={settings} onCancel={() => setSettings(false)}
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-road">
        <h2 className="text-lamp">SETTINGS</h2>
        <label className="gap-2">
          <span className={NAME}>MUSIC</span>
          <input type="range" id="music" autoFocus min={0} max={1} step={0.1} value={music}
                 className={SLIDER}
                 onChange={e => setMusic(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className={NAME}>SOUND</span>
          <input type="range" id="sound" min={0} max={1} step={0.1} value={sound}
                 className={SLIDER}
                 onChange={e => setSound(e.currentTarget.value)} />
        </label>
        <label className="gap-2">
          <span className={NAME}>SHAKE</span>
          <input type="checkbox" id="shake" checked={shake}
                 className="w-[8px] h-[8px] bg-stone accent-lamp focus:bg-parchment"
                 onChange={e => setShake(e.currentTarget.checked)} />
        </label>
        <button id="back" className={BUTTON} onClick={() => setSettings(false)}>BACK</button>
      </dialog>
    </div>
  );
}
