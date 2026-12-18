import { useState } from "preact/hooks";
import { useEvent, useField } from "frost";
import { Health, Quest, Stamina, Wallet } from "frost/components";
import "./theme.css";

export default function Hud() {
  const hp = useField("hero", Health.value);
  const maxHp = useField("hero", Health.max);
  const coins = useField("hero", Wallet.coins);
  const stamina = useField("hero", Stamina.value);
  const quest = useField("quest", Quest.text);
  const [wave, setWave] = useState(0);
  useEvent("wave_started", e => setWave(e.value));
  const low = hp < maxHp / 4;
  return (
    <div className="absolute inset-0">
      <div className="absolute left-2 top-2 flex flex-col gap-1">
        <div className="flex flex-row items-center gap-2">
          <progress value={hp} max={maxHp}
                    className={low ? "w-[100px] h-[6px] bg-ink accent-danger" : "w-[100px] h-[6px] bg-ink accent-good"} />
          <span className="text-paper">{`${hp} / ${maxHp}`}</span>
        </div>
        <progress value={stamina} max={1} className="w-[100px] h-[3px] bg-ink accent-accent" />
      </div>
      <span className="absolute left-1/2 top-2 -translate-x-1/2 w-[120px] truncate text-accent">{quest}</span>
      <span className="absolute right-2 top-2 text-paper">{`COINS ${coins}`}</span>
      {wave > 0 && (
        <span className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-xl text-accent">
          {`WAVE ${wave}`}
        </span>
      )}
    </div>
  );
}
