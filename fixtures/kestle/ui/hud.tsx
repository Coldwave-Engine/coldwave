// ui/hud.tsx: what Kestle is doing, its joints as the script reads them from the bodies,
// and the run's step and world checksum, read from the `cell` thing main.luau writes. The
// numbers are IBM Plex Sans, whose figures are all one width, so they do not jitter.
import { useField } from "frost";
import { Cell } from "frost/components";
import "./theme.css";

const GLASS = "bg-ink/40 backdrop-blur-md backdrop-saturate-120 rounded-xl border border-white/10 border-t-white/30 shadow-lg";
const PANEL = `${GLASS} p-3 flex flex-col gap-1`;
const STRIP = `${GLASS} px-3 py-2 flex flex-row gap-3 items-center`;

function Joint(props: { label: string; value: string }) {
  return (
    <div className="w-[40] flex flex-col items-start">
      <span className="font-light text-left text-dim">{props.label}</span>
      <span className="text-left text-paper">{props.value}</span>
    </div>
  );
}

export default function Hud() {
  const [step] = useField("cell", Cell.step);
  const [seconds] = useField("cell", Cell.seconds);
  const [sum] = useField("cell", Cell.sum);
  const [doing] = useField("cell", Cell.doing);
  const [mood] = useField("cell", Cell.mood);
  const [sorted] = useField("cell", Cell.sorted);
  const [dropped] = useField("cell", Cell.dropped);
  const [yaw] = useField("cell", Cell.yaw);
  const [shoulder] = useField("cell", Cell.shoulder);
  const [elbow] = useField("cell", Cell.elbow);
  const [wrist] = useField("cell", Cell.wrist);
  const [roll] = useField("cell", Cell.roll);
  const [grip] = useField("cell", Cell.grip);
  const [speed] = useField("cell", Cell.speed);
  const [shown] = useField("cell", Cell.hud);
  const dot = mood === 1 ? "bg-warm" : mood === 2 ? "bg-coral" : mood === 3 ? "bg-done" : "bg-calm";
  return (
    <div hidden={!shown} className="absolute inset-0">
      <div className={`absolute left-4 top-4 ${PANEL}`}>
        <span className="font-title text-left text-paper">Kestle</span>
        <div className="flex flex-row gap-2 items-center">
          <div className={`w-[6] h-[6] rounded-full ${dot}`} />
          <span className="text-left text-paper">{doing}</span>
        </div>
      </div>
      <div className={`absolute right-4 top-4 ${PANEL} items-end`}>
        <span className="font-light text-right text-dim">Step</span>
        <span className="font-num text-right text-paper">{`${step}`}</span>
        <span className="font-light text-right text-dim">World checksum</span>
        <span className="font-num text-right text-calm">{sum}</span>
      </div>
      <div className={`absolute left-4 bottom-4 ${STRIP}`}>
        <span className="font-light text-left text-dim">Joints, read from the bodies</span>
        <Joint label="Turret" value={`${yaw.toFixed(0)}°`} />
        <Joint label="Shoulder" value={`${shoulder.toFixed(0)}°`} />
        <Joint label="Elbow" value={`${elbow.toFixed(0)}°`} />
        <Joint label="Wrist" value={`${wrist.toFixed(0)}°`} />
        <Joint label="Roll" value={`${roll.toFixed(0)}°`} />
        <Joint label="Fingers" value={`${Math.round(grip * 1000)} mm`} />
        <Joint label="Speed" value={`${speed.toFixed(2)} m/s`} />
      </div>
      <div className={`absolute right-4 bottom-4 ${STRIP}`}>
        <span className="text-left text-dim">Sorted</span>
        <span className="font-num text-left text-paper">{`${sorted} of 6`}</span>
        <span className="text-left text-dim">Dropped</span>
        <span className="font-num text-left text-paper">{`${dropped}`}</span>
        <span className="text-left text-dim">Time</span>
        <span className="font-num text-left text-paper">{`${seconds.toFixed(1)} s`}</span>
      </div>
    </div>
  );
}
