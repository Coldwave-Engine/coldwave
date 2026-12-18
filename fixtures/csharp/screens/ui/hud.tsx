// ui/hud.tsx
import { useEffect, useState } from "preact/hooks";
import { useField } from "frost";
import { Count } from "frost/components";
import "./theme.css";

export default function Hud() {
  const [count] = useField("counter", Count.value);
  const [flash, setFlash] = useState(false);
  const turn = Math.floor(count / 30);
  useEffect(() => {
    setFlash(true);
    const id = setTimeout(() => setFlash(false), 200);
    return () => clearTimeout(id);
  }, [turn]);
  return (
    <div className="absolute inset-0 bg-ink">
      <span className="absolute left-2 top-2 text-paper">{`Steps ${count}`}</span>
      <span hidden={!flash} className="absolute right-2 top-2 text-accent">{`Turn ${turn}`}</span>
    </div>
  );
}
