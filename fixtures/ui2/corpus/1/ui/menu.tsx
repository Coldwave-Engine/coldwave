// ui/menu.tsx: title screen with a settings panel
import { useState } from "preact/hooks";
import { send, scene, useField } from "frost";
import { Settings } from "frost/components";
import "./theme.css";

const BUTTON = "w-[120px] h-[18px] bg-night focus:bg-lamp active:bg-ember disabled:bg-dim text-paper";

export default function Menu() {
  const [open, setOpen] = useState(true);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const music = useField("settings", Settings.music);
  const sound = useField("settings", Settings.sound);
  const shake = useField("settings", Settings.shake);

  return (
    <div hidden={!open} className="absolute inset-0 bg-night">
      <div hidden={settingsOpen}
           className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
        <h1 className="text-lamp text-2xl">LANTERN ROAD</h1>
        <button id="play" autoFocus className={BUTTON}
                data-nav-down="settings"
                onClick={() => { setOpen(false); send("ui_play"); scene.load("level1"); }}>
          PLAY
        </button>
        <button id="settings" className={BUTTON}
                data-nav-up="play"
                onClick={() => setSettingsOpen(true)}>
          SETTINGS
        </button>
      </div>

      <dialog open={settingsOpen} aria-modal="true" onCancel={() => setSettingsOpen(false)}
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
        <h2 className="text-lamp text-lg">SETTINGS</h2>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[40px] text-paper">MUSIC</span>
          <input id="music" type="range" min={0} max={1} step={0.1} value={music}
                 className="w-[70px] h-[8px] bg-dim accent-lamp"
                 onChange={e => send("set_music", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[40px] text-paper">SOUND</span>
          <input id="sound" type="range" min={0} max={1} step={0.1} value={sound}
                 className="w-[70px] h-[8px] bg-dim accent-lamp"
                 onChange={e => send("set_sound", e.currentTarget.value)} />
        </label>
        <label className="flex flex-row items-center gap-2">
          <span className="w-[40px] text-paper">SHAKE</span>
          <input id="shake" type="checkbox" checked={shake}
                 className="w-[10px] h-[10px] bg-dim accent-lamp"
                 onChange={e => send("set_shake", e.currentTarget.checked)} />
        </label>
        <button id="back" className={BUTTON} onClick={() => setSettingsOpen(false)}>
          BACK
        </button>
      </dialog>
    </div>
  );
}
