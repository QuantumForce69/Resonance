import { useMemo, useRef, useState, type CSSProperties } from "react";
import { formatDb } from "../lib/levels";
import { throttle } from "../lib/throttle";

export interface SliderProps {
  value: number;
  onChange: (value: number) => void;
  label: string;
  orientation?: "horizontal" | "vertical";
  disabled?: boolean;
  className?: string;
  valueText?: (value: number) => string;
  /** Positions above the lowest one. Match it to the setting, or arrow keys can move less than one step of it. */
  steps?: number;
}

/** Hardware-style fader (0..1). Holds its local value while dragging so backend echoes can't make it jump. */
export function Slider({ value, onChange, label, orientation = "horizontal", disabled, className = "", valueText, steps = 100 }: SliderProps) {
  const [local, setLocal] = useState<number | null>(null);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const emit = useMemo(() => throttle((v: number) => onChangeRef.current(v), 16), []);
  const shown = local ?? value;

  const release = () => {
    if (local !== null) onChangeRef.current(local);
    setLocal(null);
  };

  return (
    <input
      type="range"
      min={0}
      max={steps}
      step={1}
      value={Math.round(shown * steps)}
      aria-label={label}
      aria-valuetext={(valueText ?? formatDb)(shown)}
      disabled={disabled}
      style={{ "--at": shown } as CSSProperties} // for looks that colour the track up to the knob
      className={`fader ${orientation === "vertical" ? "vertical" : ""} ${className}`}
      onChange={(e) => {
        const v = Number(e.currentTarget.value) / steps;
        setLocal(v);
        emit(v);
      }}
      onPointerUp={release}
      onKeyUp={release}
      onBlur={() => setLocal(null)}
    />
  );
}
