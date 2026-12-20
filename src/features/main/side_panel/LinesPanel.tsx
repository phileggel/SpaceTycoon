import type { LineCard } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { capabilityNames } from "@/infra/i18n/capabilities";
import { formatList } from "@/ui/format/list";

/** The lines, each with its legs, what it needs and the ships running it (LIN-060, LIN-065). */
export function LinesPanel({ lines }: { lines: LineCard[] }) {
  return (
    <ul className="grid gap-3 p-4">
      {lines.map((line) => (
        <li
          key={line.id}
          id={`main-line-${line.id}`}
          data-testid={`main-line-${line.id}`}
          className="border border-white/10 p-3"
        >
          <p className="font-semibold">{line.name}</p>
          <p className="mt-1 font-mono text-xs text-slate-400">
            {t("main.lines.legs", { count: line.leg_count })}
          </p>
          {line.requires.length > 0 && (
            <p
              id={`main-line-requires-${line.id}`}
              data-testid={`main-line-requires-${line.id}`}
              className="mt-1 text-xs text-slate-300"
            >
              {t("main.lines.requires", { capabilities: capabilityNames(line.requires) })}
            </p>
          )}
          <p data-testid={`main-line-ships-${line.id}`} className="mt-1 text-xs text-slate-300">
            {line.ship_names.length > 0
              ? t("main.lines.running", { ships: formatList(line.ship_names) })
              : t("main.lines.no-ship")}
          </p>
        </li>
      ))}
    </ul>
  );
}
