import { useState } from "preact/hooks";
import { send, scene, useEvent, useField } from "frost";
import { Wallet } from "frost/components";
import "./theme.css";

const ITEMS = [
  { name: "LANTERN OIL", price: 5 }, { name: "ROPE", price: 12 },
  { name: "IRON BOOTS", price: 30 }, { name: "SILVER BELL", price: 45 },
  { name: "MAP PIECE", price: 60 }, { name: "WARM CLOAK", price: 80 },
  { name: "GLASS KEY", price: 120 }, { name: "OLD COMPASS", price: 150 },
];

function Row(props: { name: string; price: number; coins: number }) {
  return (
    <div className="w-full h-[16px] flex flex-row items-center gap-2 bg-ink">
      <span className="flex-1 text-paper">{props.name}</span>
      <span className="text-accent">{`${props.price}`}</span>
      <button disabled={props.coins < props.price}
              className="w-[36px] h-[14px] bg-dim focus:bg-accent active:bg-paper disabled:bg-panel text-paper"
              onClick={() => send("buy", props.name)}>
        BUY
      </button>
    </div>
  );
}

export default function Shop() {
  const coins = useField("hero", Wallet.coins);
  const [open, setOpen] = useState(false);
  useEvent("shop", () => setOpen(true));
  return (
    <dialog open={open} aria-modal="true" onCancel={() => { setOpen(false); scene.load("level1"); }}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
      <h2 className="text-accent text-lg">{`SHOP  COINS ${coins}`}</h2>
      <div className="w-[160px] h-[84px] overflow-y-auto flex flex-col gap-1">
        {ITEMS.map(item => <Row key={item.name} name={item.name} price={item.price} coins={coins} />)}
      </div>
      <button className="w-[120px] h-[18px] bg-ink focus:bg-accent active:bg-paper text-paper"
              onClick={() => { setOpen(false); scene.load("level1"); }}>
        LEAVE
      </button>
    </dialog>
  );
}
