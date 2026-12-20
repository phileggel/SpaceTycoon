import type { MarketView } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { formatCount } from "@/ui/format/count";
import { formatCredits, lastDelivery, marketFlow, marketTrend } from "../useMainState";

/**
 * The market (MKT-040): for each body that trades the resource,
 * what it makes or uses, its stock and its unit price — all as the backend
 * reports them — and the latest delivery.
 */
export function MarketPanel({ market }: { market: MarketView }) {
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
          {market.rows.map((row) => {
            const flow = marketFlow(row);
            const trend = marketTrend(row);
            return (
              <tr
                key={row.body_id}
                data-testid={`main-market-row-${row.body_id}`}
                className="border-t border-white/10"
              >
                <th scope="row" className="py-2 font-semibold text-slate-100">
                  {row.body_name}
                </th>
                <td className="whitespace-nowrap py-2 text-xs text-slate-400">
                  {t(flow.key, flow.params)}
                </td>
                <td className="whitespace-nowrap py-2 text-right text-slate-200">
                  {formatCount(row.stock)}
                </td>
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
          })}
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
