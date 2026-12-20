import { useState } from "react";

export interface BlockOption {
  id: string;
  label: string;
}

interface BlockSlotProps {
  /** Block kind — drives stable ids (`build-slot-{kind}`) for tests (F25). */
  kind: "engine" | "payload";
  /** Localised block name shown as the slot's caption. */
  title: string;
  /** Prompt shown while the slot is empty. */
  emptyLabel: string;
  options: BlockOption[];
  selectedId: string | null;
  onSelect: (id: string) => void;
}

/**
 * One ship block (engine or payload) drawn as a rectangle. Empty until a block
 * is chosen; clicking it opens an inline picker of catalog options, and picking
 * one fills the rectangle in draft. A filled slot reads solid + accent; an empty
 * one reads dashed + muted.
 */
export function BlockSlot({
  kind,
  title,
  emptyLabel,
  options,
  selectedId,
  onSelect,
}: BlockSlotProps) {
  const [open, setOpen] = useState(false);
  const selected = options.find((option) => option.id === selectedId) ?? null;

  return (
    <div
      className="relative"
      onKeyDown={(event) => {
        if (event.key === "Escape") setOpen(false);
      }}
    >
      <button
        id={`build-slot-${kind}`}
        data-testid={`build-slot-${kind}`}
        className={`flex h-28 w-full flex-col items-start justify-center gap-1 border-2 px-5 text-left transition-colors ${
          selected
            ? "border-accent bg-accent/10"
            : "border-dashed border-white/25 bg-white/[0.03] hover:border-white/40"
        }`}
        aria-haspopup="true"
        aria-expanded={open}
        aria-label={title}
        onClick={() => setOpen((value) => !value)}
        type="button"
      >
        <span className="text-xs font-semibold uppercase tracking-wide text-slate-400">
          {title}
        </span>
        <span className={selected ? "text-lg font-semibold text-slate-100" : "text-slate-400"}>
          {selected ? selected.label : emptyLabel}
        </span>
      </button>

      {open && (
        <ul
          className="absolute left-0 right-0 z-10 mt-1 max-h-64 overflow-auto border border-white/20 bg-deep shadow-xl"
          aria-label={title}
        >
          {options.map((option) => (
            <li key={option.id}>
              <button
                id={`build-option-${option.id}`}
                data-testid={`build-option-${option.id}`}
                className={`block w-full px-5 py-2 text-left text-sm hover:bg-white/10 ${
                  option.id === selectedId ? "text-accent" : "text-slate-200"
                }`}
                aria-current={option.id === selectedId}
                onClick={() => {
                  onSelect(option.id);
                  setOpen(false);
                }}
                type="button"
              >
                {option.label}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
