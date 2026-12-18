// ui/numbers.tsx: numbers and text written as TypeScript writes them, hidden: the world
// holds each text, so a browser's checksum says its conversions are the native ones.
export default function Numbers() {
  return (
    <div hidden={true} className="absolute inset-0 flex flex-col">
      <span>{(0.125).toFixed(2)}</span>
      <span>{(2.5).toFixed(0)}</span>
      <span>{(-2.5).toFixed(0)}</span>
      <span>{(1.25).toFixed(1)}</span>
      <span>{(1.005).toFixed(2)}</span>
      <span>{(0.0000005).toFixed(6)}</span>
      <span>{String(0.1 + 0.2)}</span>
      <span>{String(1e21)}</span>
      <span>{String(1e-7)}</span>
      <span>{String(123.456)}</span>
      <span>{String(Number("0x1f") + parseInt("-0x1A") + parseFloat(" 3.5kg"))}</span>
      <span>{String(Math.round(-2.5) + Math.round(0.49999999999999994))}</span>
      <span>{String(Math.sqrt(2))}</span>
    </div>
  );
}
