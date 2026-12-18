// ui/hud.tsx: shown during play
import { useState } from "preact/hooks";
import { send, useEvent, useField } from "frost";
import { Health, Quest, Stamina, Wallet } from "frost/components";
import "./theme.css";

export default function Hud() {
  const hp = useField("hero", Health.value);
  const hpMax = useField("hero", Health.max);
  const stamina = useField("hero", Stamina.value);
  const coins = useField("hero", Wallet.coins);
  const quest = useField("quest", Quest.text);

  // Every screen is in every scene, so the HUD hides itself outside play.
  const [playing, setPlaying] = useState(false);
  useEvent("ui_play", () => setPlaying(true));
  useEvent("ui_shop_open", () => setPlaying(false));
  useEvent("ui_shop_leave", () => setPlaying(true));

  // "Wave N" for two seconds. There is no timer here, so a game script is asked
  // to send ui_wave_hide back after the given seconds.
  const [wave, setWave] = useState(0);
  const [banner, setBanner] = useState(false);
  useEvent("wave_started", e => {
    setWave(e.value);
    setBanner(true);
    send("ui_wave_timer", 2);
  });
  useEvent("ui_wave_hide", () => setBanner(false));

  const low = hp < hpMax / 4;

  return (
    <div hidden={!playing} className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-col gap-1">
        <div className="flex flex-row items-center gap-2">
          <progress value={hp} max={hpMax}
                    className={low ? "w-[80px] h-[6px] bg-dim accent-danger"
                                   : "w-[80px] h-[6px] bg-dim accent-health"} />
          <span className="text-paper">{`${Math.round(hp)} / ${Math.round(hpMax)}`}</span>
        </div>
        <progress value={stamina} max={1} className="w-[80px] h-[3px] bg-dim accent-stamina" />
      </div>

      <span className="absolute left-1/2 -translate-x-1/2 top-2 w-[120px] truncate text-paper">
        {quest}
      </span>

      <span className="absolute right-2 top-2 text-lamp">{`COINS ${coins}`}</span>

      <span hidden={!banner}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-lamp text-2xl">
        {`Wave ${wave}`}
      </span>
    </div>
  );
}
