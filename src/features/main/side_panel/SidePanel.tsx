import { t } from "@/infra/i18n";
import type { KeyboardEvent, ReactNode } from "react";

const TABS = ["fleet", "market", "lines"] as const;
export type Tab = (typeof TABS)[number];

/** The tab each key reaches from another, around the ends. */
const REACHED: Record<Tab, Partial<Record<string, Tab>>> = {
  fleet: { ArrowLeft: "lines", ArrowRight: "market", Home: "fleet", End: "lines" },
  market: { ArrowLeft: "fleet", ArrowRight: "lines", Home: "fleet", End: "lines" },
  lines: { ArrowLeft: "market", ArrowRight: "fleet", Home: "fleet", End: "lines" },
};

/**
 * The panel beside the map: the fleet, the market or the lines, one at a time
 * (LIN-067), over a foot that stays in sight (LIN-071). Every tab stays mounted,
 * so what was begun in one is still there on the way back (LIN-070).
 */
export function SidePanel({
  selected,
  onSelect,
  tabs,
  foot,
}: {
  selected: Tab;
  onSelect: (tab: Tab) => void;
  tabs: Record<Tab, ReactNode>;
  foot: ReactNode;
}) {
  const onKeyDown = (event: KeyboardEvent) => {
    const reached = REACHED[selected][event.key];
    if (reached === undefined) return;
    event.preventDefault();
    onSelect(reached);
    document.getElementById(`main-tab-${reached}`)?.focus();
  };
  return (
    <aside className="flex w-[400px] shrink-0 flex-col border-l border-white/10 bg-white/[0.03]">
      <div
        role="tablist"
        aria-label={t("main.panel.label")}
        className="flex shrink-0 border-b border-white/10"
      >
        {TABS.map((tab) => (
          <button
            key={tab}
            id={`main-tab-${tab}`}
            data-testid={`main-tab-${tab}`}
            role="tab"
            aria-selected={tab === selected}
            aria-controls={`main-panel-${tab}`}
            tabIndex={tab === selected ? 0 : -1}
            className={`flex-1 border-b-2 py-3 text-sm font-semibold ${
              tab === selected
                ? "border-accent text-slate-100"
                : "border-transparent text-slate-400 hover:bg-white/10"
            }`}
            onClick={() => onSelect(tab)}
            onKeyDown={onKeyDown}
            type="button"
          >
            {t(`main.panel.${tab}`)}
          </button>
        ))}
      </div>
      {TABS.map((tab) => (
        <div
          key={tab}
          id={`main-panel-${tab}`}
          data-testid={`main-panel-${tab}`}
          role="tabpanel"
          aria-labelledby={`main-tab-${tab}`}
          hidden={tab !== selected}
          // A list too long for the panel is scrolled from the keyboard too.
          tabIndex={0}
          // `relative`: else what a row positions, such as a label for screen
          // readers only, escapes the panel and makes the page scroll.
          className="relative min-h-0 flex-1 overflow-y-auto"
        >
          {tabs[tab]}
        </div>
      ))}
      <div className="shrink-0 border-t border-white/10 p-3">{foot}</div>
    </aside>
  );
}
