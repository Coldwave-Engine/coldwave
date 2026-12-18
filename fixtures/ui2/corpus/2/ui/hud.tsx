import { useState } from "preact/hooks";
import { useField, useEvent } from "frost";
import { Health, Wallet, Stamina, Quest } from "frost/components";
import "./theme.css";

export default function Hud() {
  const health = useField("hero", Health.value);
  const max = useField("hero", Health.max);
  const coins = useField("hero", Wallet.coins);
  const stamina = useField("hero", Stamina.value);
  const quest = useField("quest", Quest.text);
  const [wave, setWave] = useState(0);
  useEvent("wave_started", e => setWave(e.value));
  // no timer exists: hide the banner on the next pickup as a stand-in for "two seconds"
  useEvent("coin_picked", () => setWave(0));
  const low = health * 4 < max;
  return (
    <div className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-col gap-1">
        <div className="flex flex-row items-center gap-2">
          <progress value={health} max={max}
                    className={low ? "w-[90px] h-[8px] bg-ink accent-bad" : "w-[90px] h-[8px] bg-ink accent-good"} />
          <span className="text-paper">{`${health} / ${max}`}</span>
        </div>
        <progress value={stamina} max={1} className="w-[90px] h-[3px] bg-ink accent-accent" />
      </div>
      <span className="absolute left-1/2 top-2 -translate-x-1/2 w-[120px] truncate text-paper">{quest}</span>
      <span className="absolute right-2 top-2 text-accent">{`COINS ${coins}`}</span>
      {wave > 0 && <span className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-accent text-2xl">{`Wave ${wave}`}</span>}
    </div>
  );
}
