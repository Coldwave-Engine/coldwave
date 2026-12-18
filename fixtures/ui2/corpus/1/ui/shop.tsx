// ui/shop.tsx: the shop, in the shop scene
import { useState } from "preact/hooks";
import { send, scene, useEvent, useField } from "frost";
import { Wallet } from "frost/components";
import "./theme.css";

const ITEMS = [
  { name: "LANTERN OIL", price: 5 },
  { name: "ROPE", price: 12 },
  { name: "IRON BOOTS", price: 30 },
  { name: "SILVER BELL", price: 45 },
  { name: "MAP PIECE", price: 60 },
  { name: "WARM CLOAK", price: 80 },
  { name: "GLASS KEY", price: 120 },
  { name: "OLD COMPASS", price: 150 },
];

const BUTTON = "w-[120px] h-[18px] bg-night focus:bg-lamp active:bg-ember disabled:bg-dim text-paper";
const BUY = "w-[30px] h-[14px] bg-night focus:bg-lamp active:bg-ember disabled:bg-dim text-paper";

function Row(props: { name: string; price: number; coins: number }) {
  return (
    <div className="w-full h-[16px] flex flex-row items-center gap-2 bg-panel">
      <span className="flex-1 truncate text-paper">{props.name}</span>
      <span className="w-[24px] text-lamp">{String(props.price)}</span>
      <button disabled={props.coins < props.price} className={BUY}
              onClick={() => send("buy", props.name)}>
        BUY
      </button>
    </div>
  );
}

export default function Shop() {
  const coins = useField("hero", Wallet.coins);
  // Every screen is in every scene; the shop scene's script announces itself.
  const [open, setOpen] = useState(false);
  useEvent("ui_shop_open", () => setOpen(true));

  const leave = () => {
    setOpen(false);
    send("ui_shop_leave");
    scene.load("level1");
  };

  return (
    <dialog open={open} aria-modal="true" onCancel={leave}
            className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col items-center gap-2 p-3 bg-panel">
      <h2 className="text-lamp text-lg">SHOP</h2>
      <span className="text-paper">{`COINS ${coins}`}</span>
      <div className="w-[140px] h-[80px] overflow-y-auto flex flex-col gap-1">
        {ITEMS.map(item => <Row key={item.name} name={item.name} price={item.price} coins={coins} />)}
      </div>
      <button id="leave" className={BUTTON} onClick={leave}>LEAVE</button>
    </dialog>
  );
}
