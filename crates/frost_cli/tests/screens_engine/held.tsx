// A screen for `tests/screens_engine.rs`: what changes and what does not, for the test that a screen
// run in part does what it does run whole.
import { useEffect, useState } from "preact/hooks";
import { send } from "frost";
import "./theme.css";

function Held(props: { items: number[]; n: number; tag: string }) {
  const [held, setHeld] = useState(props.items);
  const [first] = useState(props.items);
  useEffect(() => {
    send("row", props.n);
    const id = setTimeout(() => setHeld(props.items), 20);
    return () => clearTimeout(id);
  }, [props.n]);
  useEffect(() => {
    send("every", props.n);
  });
  return (
    <div className="flex flex-col">
      <span className="text-paper">{`${props.tag} ${held === props.items} ${first === props.items} ${props.n}`}</span>
    </div>
  );
}

function Maybe(props: { n: number }) {
  const [count, setCount] = useState(0);
  useEffect(() => {
    send("maybe", props.n);
    setCount(c => c + 1);
  }, [props.n]);
  return <span className="text-paper">{`${count}`}</span>;
}

function Chip(props: { n: number; slow: number }) {
  return <span className="text-accent">{`${props.n} ${props.slow % 3}`}</span>;
}

const SLOTS = [1, 2, 3];

export default function Menu() {
  const [tick, setTick] = useState(0);
  const [kept, setKept] = useState<number[]>([]);
  const list = [tick % 2, 3];
  const slow = Math.floor(tick / 4);
  const pair = { a: slow };
  useEffect(() => {
    const id = setTimeout(() => setTick(t => t + 1), 30);
    return () => clearTimeout(id);
  }, [tick]);
  useEffect(() => {
    if (tick % 3 === 0) {
      setKept(list);
    }
  }, [tick]);
  return (
    <div className="absolute inset-0 bg-panel">
      <span className="text-paper">{`${kept === list} ${kept.length} ${tick}`}</span>
      <Held items={list} n={slow} tag="fresh" />
      <Held items={kept} n={slow} tag="kept" />
      {slow % 2 === 0 && <Maybe n={slow} />}
      <span hidden={pair.a % 2 === 0} className="text-accent">{`${slow}`}</span>
      <div className="flex flex-row">{SLOTS.filter(n => n <= slow % 4).map(n => <Chip key={n} n={n} slow={slow} />)}</div>
    </div>
  );
}
