// ui/hud.tsx
import { useEffect, useState } from "preact/hooks";
import { useEvent, useField } from "frost";
import { Health, Wallet } from "frost/components";
import "./theme.css";

export default function Hud() {
  const [hp] = useField("hero", Health.value);
  const [max] = useField("hero", Health.max);
  const [coins] = useField("hero", Wallet.coins);
  const [wave, setWave] = useState(0);
  const [shown, setShown] = useState(0);        // how many banners: each starts the timeout again
  const [banner, setBanner] = useState(false);
  useEvent("wave_started", e => { setWave(e.value); setBanner(true); setShown(n => n + 1); });
  useEffect(() => {
    const id = setTimeout(() => setBanner(false), 2000);
    return () => clearTimeout(id);
  }, [shown]);
  const low = hp < max / 4;
  return (
    <div className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-row gap-2">
        <progress value={hp} max={max}
                  className={`w-[80] h-[6] rounded-full bg-ink ${low ? "accent-bad" : "accent-good"}`} />
        <span className="text-paper">{`${Math.round(hp)} / ${Math.round(max)}`}</span>
      </div>
      <span className="absolute right-2 top-2 text-paper">{`Coins ${coins}`}</span>
      <span hidden={!banner}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-accent text-2xl">
        {`Wave ${wave}`}
      </span>
    </div>
  );
}
