import type { Setting } from "../bridge";
import { Button } from "./ui/button";

/** One-of-many as pills; the value the Speaker has (or was asked for) is filled. */
export function Pills<T extends number | string>({
  label,
  options,
  selected,
  onPick,
}: {
  label: string;
  options: { id: T; label: string }[];
  selected: T | null;
  onPick: (id: T) => void;
}) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap justify-center gap-1">
      {options.map((o) => (
        <Button key={o.id} variant="pill" aria-pressed={o.id === selected} onClick={() => onPick(o.id)}>
          {o.label}
        </Button>
      ))}
    </div>
  );
}

export const pending = (...settings: (Setting<unknown> | null | { pending: boolean })[]) =>
  settings.some((s) => s?.pending);
