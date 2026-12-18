// ui/hud.tsx
import { useEffect, useState } from "preact/hooks";
import { useEvent, useField } from "frost";
import { Health, Quest, Stamina, Wallet } from "frost/components";
import "./theme.css";

export default function Hud() {
  const [hp] = useField("hero", Health.value);
  const [max] = useField("hero", Health.max);
  const [stamina] = useField("hero", Stamina.value);
  const [coins] = useField("hero", Wallet.coins);
  const [quest] = useField("quest", Quest.text);
  const [wave, setWave] = useState(0);
  const [serial, setSerial] = useState(0);
  const [banner, setBanner] = useState(false);
  useEvent("wave_started", e => {
    setWave(e.value);
    setSerial(s => s + 1);
    setBanner(true);
  });
  // Keyed on a counter, not the wave number, so a repeated wave number still restarts the two seconds.
  useEffect(() => {
    const id = setTimeout(() => setBanner(false), 2000);
    return () => clearTimeout(id);
  }, [serial]);
  const low = hp < max / 4;
  return (
    <div className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-col gap-1">
        <div className="flex flex-row gap-2">
          <progress value={hp} max={max}
                    className={`w-[80px] h-[6px] bg-ink ${low ? "accent-bad" : "accent-good"}`} />
          <span className="text-paper">{`${Math.round(hp)} / ${Math.round(max)}`}</span>
        </div>
        <progress value={stamina} max={1} className="w-[80px] h-[3px] bg-ink accent-accent" />
      </div>
      <span className="absolute left-1/2 top-2 -translate-x-1/2 w-[120px] truncate text-center text-paper">
        {quest}
      </span>
      <span className="absolute right-2 top-2 text-paper">{`COINS ${coins}`}</span>
      <span hidden={!banner}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-accent text-2xl">
        {`WAVE ${wave}`}
      </span>
    </div>
  );
}
