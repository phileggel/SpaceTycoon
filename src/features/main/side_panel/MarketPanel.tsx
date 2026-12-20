import type { MarketRow, MarketView } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { formatCount } from "@/ui/format/count";
import { formatCredits, lastDelivery, marketFlow, marketTrend } from "../useMainState";
import { useInSight } from "./useInSight";

/**
 * The market (MKT-040): for each body that trades the resource,
 * what it makes or uses, its stock and its unit price — all as the backend
 * reports them — and the latest delivery.
 */
export function MarketPanel({
  market,
  chosenId,
  onChoose,
}: {
  market: MarketView;
  chosenId: string | null;
  onChoose: (bodyId: string | null) => void;
}) {
  const delivery = lastDelivery(market);
  return (
    <section data-testid="main-market" className="px-3 py-3">
      <p id="main-market-label" className="text-xs uppercase text-slate-400">
        {t("main.market.label", { resource: market.resource_name })}
      </p>
      <table className="mt-3 w-full text-left text-sm" aria-labelledby="main-market-label">
        <thead className="text-xs uppercase text-slate-400">
          <tr>
            <th scope="col" className="pb-2 font-normal">
              {t("main.market.body")}
            </th>
            <th scope="col" className="pb-2 font-normal">
              {t("main.market.flow")}
            </th>
            <th scope="col" className="whitespace-nowrap pb-2 text-right font-normal">
              {t("main.market.stock")}
            </th>
            <th scope="col" className="whitespace-nowrap pb-2 text-right font-normal">
              {t("main.market.price")}
            </th>
          </tr>
        </thead>
        <tbody>
          {market.rows.map((row) => (
            <MarketLine
              key={row.body_id}
              row={row}
              chosen={row.body_id === chosenId}
              onChoose={onChoose}
            />
          ))}
        </tbody>
      </table>
      {delivery && (
        <p data-testid="main-market-delivery" className="mt-3 text-xs text-slate-400">
          {t(delivery.key, delivery.params)}{" "}
          <span className="font-semibold text-gain">
            {t("main.market.delivery-earned", delivery.params)}
          </span>
        </p>
      )}
    </section>
  );
}

/** A body's market, marked and in sight when the body is chosen (LIN-073). */
function MarketLine({
  row,
  chosen,
  onChoose,
}: {
  row: MarketRow;
  chosen: boolean;
  onChoose: (bodyId: string | null) => void;
}) {
  const flow = marketFlow(row);
  const trend = marketTrend(row);
  return (
    <tr
      ref={useInSight<HTMLTableRowElement>(chosen)}
      data-testid={`main-market-row-${row.body_id}`}
      className={`border-t border-white/10 ${chosen ? "bg-accent/10 outline -outline-offset-1 outline-accent" : ""}`}
    >
      <th scope="row" className="py-2 font-semibold text-slate-100">
        <button
          id={`main-market-choose-${row.body_id}`}
          data-testid={`main-market-choose-${row.body_id}`}
          className="text-left hover:underline"
          aria-pressed={chosen}
          onClick={() => onChoose(chosen ? null : row.body_id)}
          type="button"
        >
          {row.body_name}
        </button>
      </th>
      <td className="whitespace-nowrap py-2 text-xs text-slate-400">{t(flow.key, flow.params)}</td>
      <td className="whitespace-nowrap py-2 text-right text-slate-200">{formatCount(row.stock)}</td>
      <td className="whitespace-nowrap py-2 text-right text-slate-200">
        {formatCredits(row.price)}
        {trend && (
          <span
            data-testid={`main-market-trend-${row.body_id}`}
            className="ml-1 text-slate-400"
            role="img"
            aria-label={t(trend.labelKey)}
          >
            {trend.arrow}
          </span>
        )}
      </td>
    </tr>
  );
}
