// ui/shop.tsx
import { scene, send, useField } from "frost";
import { Wallet } from "frost/components";
import "./theme.css";

const ITEMS = [
  { name: "LAMP OIL", price: 5 }, { name: "ROPE", price: 12 }, { name: "BOOTS", price: 30 },
  { name: "BELL", price: 45 }, { name: "MAP", price: 60 }, { name: "CLOAK", price: 80 },
  { name: "KEY", price: 120 }, { name: "COMPASS", price: 150 },
];

function Row(props: { name: string; price: number; coins: number }) {
  return (
    <div className="w-full h-[14] flex flex-row gap-2 bg-ink rounded-sm">
      <span className="flex-1 text-left text-paper">{props.name}</span>
      <span className="text-accent">{props.price}</span>
      <button disabled={props.coins < props.price}
              className="w-[30] h-[12] rounded-sm bg-raised text-paper focus:bg-accent focus:text-ink disabled:bg-panel disabled:text-dim"
              onClick={() => send("buy", props.name)}>
        Buy
      </button>
    </div>
  );
}

export default function Shop() {
  const [coins] = useField("hero", Wallet.coins);
  return (
    <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-panel rounded-lg border border-raised shadow-xl">
      <h2 className="text-accent">{`Coins: ${coins}`}</h2>
      <div className="w-[150] h-[70] overflow-y-auto flex flex-col gap-1">
        {ITEMS.map(item => <Row key={item.name} name={item.name} price={item.price} coins={coins} />)}
      </div>
      <button autoFocus className="w-[120] h-[18] rounded-md bg-ink text-paper focus:bg-accent focus:text-ink"
              onClick={() => scene.load("level1.toml")}>
        Leave
      </button>
    </div>
  );
}
