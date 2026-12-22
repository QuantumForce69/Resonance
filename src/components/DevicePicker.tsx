import type { Device } from "../lib/types";

interface Props {
  id: string;
  devices: Device[];
  value: string | null;
  /** Text of the choice that picks no device. Leave out when one must always be picked. */
  empty?: string;
  onChange: (id: string | null) => void;
  className?: string;
}

/** A drop-down of devices. */
export function DevicePicker({ id, devices, value, empty, onChange, className = "" }: Props) {
  return (
    <select id={id} className={`field-select ${className}`} value={value ?? ""} onChange={(e) => onChange(e.currentTarget.value || null)}>
      {empty !== undefined && <option value="">{empty}</option>}
      {devices.map((d) => (
        <option key={d.id} value={d.id}>
          {d.name}
        </option>
      ))}
    </select>
  );
}
