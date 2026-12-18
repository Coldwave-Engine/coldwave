// ui/shop.tsx
import { scene, send, useField } from "frost";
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
    <div className="w-full h-[14px] flex flex-row gap-2 bg-stone">
      <span className="flex-1 text-left text-parchment">{props.name}</span>
      <span className="text-lamp">{props.price}</span>
      <button disabled={props.coins < props.price}
              className="w-[30px] h-[12px] bg-road text-parchment focus:bg-lamp focus:text-night disabled:text-stone"
              onClick={() => send("buy", props.name)}>
        BUY
      </button>
    </div>
  );
}

export default function Shop() {
  const [coins] = useField("hero", Wallet.coins);
  return (
    <div className="absolute inset-0 bg-night">
      <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex flex-col gap-2 p-3 bg-road">
        <h2 className="text-lamp">{`COINS ${coins}`}</h2>
        <div className="w-[170px] h-[90px] overflow-y-auto flex flex-col gap-1">
          {ITEMS.map(item => <Row key={item.name} name={item.name} price={item.price} coins={coins} />)}
        </div>
        <button id="leave" autoFocus className="w-[120px] h-[18px] bg-stone text-parchment focus:bg-lamp focus:text-night"
                onClick={() => scene.load("level1.toml")}>
          LEAVE
        </button>
      </div>
    </div>
  );
}
