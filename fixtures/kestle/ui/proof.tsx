// ui/proof.tsx: the film's two proof cards, drawn by the game from what the engine's own
// tools measured (sweep/results.toml, read by main.luau into `proof` and `v1`..`v64`).
// 1: the recorded run played again, its checksums; 2: the grip sweep from one snapshot.
import { useField } from "frost";
import { Proof, Variant } from "frost/components";
import "./theme.css";

const GLASS = "bg-ink/55 backdrop-blur-md rounded-xl border border-white/10 border-t-white/30 shadow-xl";

const GRID = [
  ["v1", "v2", "v3", "v4", "v5", "v6", "v7", "v8"],
  ["v9", "v10", "v11", "v12", "v13", "v14", "v15", "v16"],
  ["v17", "v18", "v19", "v20", "v21", "v22", "v23", "v24"],
  ["v25", "v26", "v27", "v28", "v29", "v30", "v31", "v32"],
  ["v33", "v34", "v35", "v36", "v37", "v38", "v39", "v40"],
  ["v41", "v42", "v43", "v44", "v45", "v46", "v47", "v48"],
  ["v49", "v50", "v51", "v52", "v53", "v54", "v55", "v56"],
  ["v57", "v58", "v59", "v60", "v61", "v62", "v63", "v64"],
];

function Tile(props: { name: string }) {
  const [grip] = useField(props.name, Variant.grip);
  const [sorted] = useField(props.name, Variant.sorted);
  const [dropped] = useField(props.name, Variant.dropped);
  const [seconds] = useField(props.name, Variant.seconds);
  const [lit] = useField(props.name, Variant.lit);
  const fill = sorted === 6 ? "bg-done/70" : sorted >= 4 ? "bg-warm/70" : "bg-coral/70";
  return (
    <div className={`w-[58] h-[34] rounded-md flex flex-col items-center justify-center ${lit ? fill : "bg-white/10"}`}>
      <span className="font-light text-paper">{grip < 10 ? `${grip.toFixed(1)} N` : `${grip.toFixed(0)} N`}</span>
      <span className="text-paper">{lit ? `${sorted}/6 ${dropped > 0 ? `· ${dropped}↓` : ""}` : ""}</span>
      <span className="font-light text-paper">{lit && seconds > 0 ? `${seconds.toFixed(0)} s` : ""}</span>
    </div>
  );
}

// A row is clipped to its eight tiles: a list whose rows are components leaves the 24
// slots past its length shown (they are not hidden by name), so the box cuts them off.
function Row(props: { names: string[] }) {
  return (
    <div className="w-[471] h-[34] overflow-hidden flex flex-row gap-1">
      {props.names.map(n => <Tile key={n} name={n} />)}
    </div>
  );
}

export default function ProofCards() {
  const [shown] = useField("proof", Proof.shown);
  const [steps] = useField("proof", Proof.steps);
  const [run] = useField("proof", Proof.run);
  const [a1] = useField("proof", Proof.a1);
  const [a2] = useField("proof", Proof.a2);
  const [a3] = useField("proof", Proof.a3);
  const [a4] = useField("proof", Proof.a4);
  const [b1] = useField("proof", Proof.b1);
  const [b2] = useField("proof", Proof.b2);
  const [b3] = useField("proof", Proof.b3);
  const [b4] = useField("proof", Proof.b4);
  const [at] = useField("proof", Proof.at);
  const [snap] = useField("proof", Proof.snap);
  const [again] = useField("proof", Proof.again);
  return (
    <div className="absolute inset-0">
      <div hidden={shown !== 1} className={`absolute right-8 top-1/2 -translate-y-1/2 ${GLASS} p-6 flex flex-col gap-2`}>
        <span className="font-title text-left text-paper">The same run, played again</span>
        <span className="font-light text-left text-dim">{`frost test: ok, ${steps} steps to run checksum`}</span>
        <span className="font-num text-left text-calm">{run}</span>
        <span className="font-light text-left text-dim">World checksum on the way, the same in arm64, WebGPU, WebGL2</span>
        <div className="flex flex-row gap-4">
          <div className="flex flex-col gap-1 items-start">
            <span className="font-light text-left text-dim">Step</span>
            <span className="font-num text-left text-paper">{a1}</span>
            <span className="font-num text-left text-paper">{a2}</span>
            <span className="font-num text-left text-paper">{a3}</span>
            <span className="font-num text-left text-paper">{a4}</span>
          </div>
          <div className="flex flex-col gap-1 items-start">
            <span className="font-light text-left text-dim">Checksum</span>
            <span className="font-num text-left text-calm">{b1}</span>
            <span className="font-num text-left text-calm">{b2}</span>
            <span className="font-num text-left text-calm">{b3}</span>
            <span className="font-num text-left text-calm">{b4}</span>
          </div>
        </div>
      </div>
      <div hidden={shown !== 2} className={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 ${GLASS} p-4 flex flex-col gap-2`}>
        <span className="font-title text-left text-paper">64 grip forces from one snapshot</span>
        <span className="font-light text-left text-dim">{`Snapshot at step ${at} (${snap}), each force played on to a tidy yard. Things sorted, dropped, time.`}</span>
        <div className="flex flex-col gap-1">
          {GRID.map((names, i) => <Row key={`r${i}`} names={names} />)}
        </div>
        <span className="font-light text-left text-dim">{again ? "Played again from the same snapshot: the same checksum, every one." : ""}</span>
      </div>
    </div>
  );
}
