import { BuildView } from "@/features/shipyard";
import { SpaceCanvas } from "@/features/space_view";
import type { FleetShip, MarketView } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { capabilityNames } from "@/infra/i18n/capabilities";
import { logger } from "@/infra/logger";
import { formatCount } from "@/ui/format/count";
import { formatList } from "@/ui/format/list";
import { useEffect, useRef, useState } from "react";
import {
  blockerParams,
  blockerReason,
  formatCredits,
  lastDelivery,
  loadWarning,
  marketFlow,
  marketTrend,
  saveSlotStatus,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
  useMainState,
} from "./useMainState";

/**
 * How each ship state is marked: its colour (docs/asset-pipeline.md § Palette),
 * and a sign so that the colour never says it alone.
 */
const STATE_MARK: Record<FleetShip["activity"]["kind"], { sign: string; colour: string }> = {
  idle: { sign: "■", colour: "text-idle" },
  loading: { sign: "◆", colour: "text-loading" },
  "in-transit": { sign: "▶", colour: "text-transit" },
};

export function Main() {
  const {
    world,
    failure,
    saveSlot,
    save,
    load,
    isBusy,
    simSpeed,
    speeds,
    tickPeriodMs,
    refresh,
    setSpeed,
    beginBuild,
    endBuild,
    assignToLine,
    unassign,
    scrap,
  } = useMainState();

  // Build view: the backend pauses the world while it is open (SHB-064) and
  // restores the speed when it closes, cancelled or built (SHB-065). The view
  // only says when it opens and closes (SHB-066). Both calls catch their own
  // failure and show it in the error alert, so the promises are not awaited.
  const [buildOpen, setBuildOpen] = useState(false);
  const [confirmingLoad, setConfirmingLoad] = useState(false);
  const openBuild = () => {
    void beginBuild();
    setBuildOpen(true);
  };
  const closeBuild = () => {
    setBuildOpen(false);
    void endBuild();
  };

  useEffect(() => {
    let isMounted = true;
    logger.info("main mounted");
    void refresh(() => isMounted);
    return () => {
      isMounted = false;
    };
  }, [refresh]);

  // The line under the header: what the slot holds, or what a confirmed load will do.
  const saveLine = saveSlot && (confirmingLoad ? loadWarning(saveSlot) : saveSlotStatus(saveSlot));

  return (
    <section className="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8">
      <header className="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-5">
        <div>
          <p className="text-sm font-semibold uppercase tracking-wide text-slate-400">
            {t("shell.app.subtitle")}
          </p>
          <h1 className="mt-1 text-3xl font-bold">{t("shell.app.title")}</h1>
        </div>
        <div className="flex items-stretch gap-3">
          <div className="rounded border border-white/20 px-4 py-2 text-right">
            <p className="text-xs uppercase text-slate-400">{t("main.credits.label")}</p>
            <p
              id="main-credits"
              className={`text-2xl font-bold ${world?.in_debt ? "text-loss" : "text-slate-100"}`}
            >
              {world ? formatCredits(world.credits) : "-"}
            </p>
          </div>
          <div className="rounded border border-white/20 px-4 py-2 text-right">
            <p className="text-xs uppercase text-slate-400">{t("main.tick.label")}</p>
            <p id="main-tick" className="text-2xl font-bold text-slate-100">
              {world?.tick ?? "-"}
            </p>
          </div>
          {speeds.length > 0 && (
            <div
              className="flex items-stretch overflow-hidden border border-white/20"
              role="radiogroup"
              aria-label={t("main.simulation.speed-label")}
            >
              {speeds.map((option) => (
                <button
                  key={option}
                  id={`simulation-speed-${option}`}
                  data-testid={`simulation-speed-${option}`}
                  className={`px-3 py-2 text-sm font-semibold ${
                    simSpeed === option ? "bg-accent text-deep" : "text-slate-300 hover:bg-white/10"
                  }`}
                  role="radio"
                  aria-checked={simSpeed === option}
                  onClick={() => setSpeed(option)}
                  type="button"
                >
                  {t(`main.simulation.${option}`)}
                </button>
              ))}
            </div>
          )}
          {saveSlot && (
            <SaveControl
              canLoad={saveSlot.can_load}
              isBusy={isBusy}
              confirming={confirmingLoad}
              onConfirming={setConfirmingLoad}
              onSave={save}
              onLoad={load}
            />
          )}
        </div>
      </header>

      {saveLine && (
        <p
          id="main-save-status"
          data-testid="main-save-status"
          role="status"
          className="text-right text-xs text-slate-400"
        >
          {t(saveLine.key, saveLine.params)}
        </p>
      )}

      {failure && (
        <p role="alert" className="border border-loss/60 bg-loss/10 px-4 py-3 text-sm text-loss">
          {t(failure.key, failure.params)}
        </p>
      )}

      {world ? (
        <>
          <SpaceCanvas world={world} tickPeriodMs={tickPeriodMs} />

          <MarketPanel market={world.market} />

          <section className="border border-white/10 bg-white/[0.03] p-5">
            <p className="text-xs uppercase text-slate-400">{t("main.fleet.label")}</p>
            <ul className="mt-3 grid gap-3">
              {world.ships.map((ship) => {
                return (
                  <li
                    key={ship.id}
                    id={`main-ship-${ship.id}`}
                    data-testid={`main-ship-${ship.id}`}
                    className="border border-white/10 p-4"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-4">
                      <div>
                        <h3 className="text-xl font-semibold">
                          {ship.name}
                          {ship.capabilities.map((capability) => (
                            <span
                              key={capability}
                              id={`main-ship-capability-${ship.id}-${capability}`}
                              data-testid={`main-ship-capability-${ship.id}-${capability}`}
                              className="ml-2 border border-white/20 px-2 py-0.5 text-xs font-mono uppercase text-slate-300"
                            >
                              {capabilityNames([capability])}
                            </span>
                          ))}
                        </h3>
                        <dl className="mt-2 grid gap-x-6 gap-y-1 text-sm text-slate-300 sm:grid-cols-3">
                          <div>
                            <dt className="text-xs uppercase text-slate-400">
                              {t("main.ship.engine")}
                            </dt>
                            <dd>{shipEngineLabel(ship)}</dd>
                          </div>
                          <div>
                            <dt className="text-xs uppercase text-slate-400">
                              {t("main.ship.payload")}
                            </dt>
                            <dd>{shipPayloadLabel(ship)}</dd>
                          </div>
                          <div>
                            <dt className="text-xs uppercase text-slate-400">
                              {t("main.ship.age", { age: ship.engine.age })}
                            </dt>
                            <dd
                              data-testid={`main-ship-status-${ship.id}`}
                              className="text-slate-300"
                            >
                              {ship.line_name && (
                                <span className="text-slate-100">{ship.line_name} — </span>
                              )}
                              <span
                                className={`font-semibold ${STATE_MARK[ship.activity.kind].colour}`}
                              >
                                <span aria-hidden="true">
                                  {STATE_MARK[ship.activity.kind].sign}
                                </span>{" "}
                                {shipStatus(ship)}
                              </span>
                              {ship.cargo_units !== null && (
                                <span
                                  data-testid={`main-ship-cargo-${ship.id}`}
                                  className="block text-slate-400"
                                >
                                  {t("main.ship.carrying", {
                                    units: ship.cargo_units,
                                    resource: world.market.resource_name,
                                  })}
                                </span>
                              )}
                            </dd>
                          </div>
                        </dl>
                      </div>

                      <div className="flex items-center gap-3">
                        {ship.can_unassign && (
                          <button
                            id={`main-unassign-${ship.id}`}
                            data-testid={`main-unassign-${ship.id}`}
                            className="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
                            disabled={isBusy}
                            onClick={() => unassign(ship.id)}
                            type="button"
                          >
                            {t("main.lines.unassign")}
                          </button>
                        )}
                        {ship.parks_on_arrival && (
                          <p
                            id={`main-parking-${ship.id}`}
                            data-testid={`main-parking-${ship.id}`}
                            role="status"
                            className="px-4 py-2 text-sm text-slate-400"
                          >
                            {t("main.lines.parking")}
                          </p>
                        )}
                        {ship.can_scrap && (
                          <ScrapControl shipId={ship.id} isBusy={isBusy} onScrap={scrap} />
                        )}
                      </div>
                    </div>

                    {ship.line_options.length > 0 && (
                      <div
                        data-testid={`main-assign-row-${ship.id}`}
                        className="mt-4 border-t border-white/10 pt-3"
                      >
                        <p
                          id={`main-assign-label-${ship.id}`}
                          className="text-xs uppercase text-slate-400"
                        >
                          {t("main.ship.assign-to")}
                        </p>
                        <ul
                          aria-labelledby={`main-assign-label-${ship.id}`}
                          className="mt-2 flex flex-wrap gap-x-4 gap-y-2"
                        >
                          {ship.line_options.map((option) => (
                            <li key={option.line_id}>
                              <button
                                id={`main-assign-${ship.id}-${option.line_id}`}
                                data-testid={`main-assign-${ship.id}-${option.line_id}`}
                                className="border border-accent bg-accent px-3 py-1.5 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
                                aria-label={t("main.ship.assign-label", {
                                  shipName: ship.name,
                                  lineName: option.line_name,
                                })}
                                aria-describedby={
                                  option.blocker
                                    ? `main-blocker-reason-${ship.id}-${option.line_id}`
                                    : undefined
                                }
                                disabled={isBusy || !option.eligible}
                                onClick={() => assignToLine(ship.id, option.line_id)}
                                type="button"
                              >
                                {option.line_name}
                              </button>
                              {option.blocker && (
                                <p
                                  id={`main-blocker-reason-${ship.id}-${option.line_id}`}
                                  data-testid={`main-blocker-reason-${ship.id}-${option.line_id}`}
                                  className="mt-1 text-xs text-slate-400"
                                >
                                  {t(blockerReason(option.blocker), blockerParams(option.blocker))}
                                </p>
                              )}
                            </li>
                          ))}
                        </ul>
                      </div>
                    )}

                    {ship.activity.kind === "in-transit" && (
                      <div className="mt-4">
                        <div className="mb-2 flex justify-between text-sm text-slate-300">
                          <span>{t("main.ship.progress")}</span>
                          <span>
                            {ship.activity.progress_ticks} / {ship.activity.duration_ticks}
                          </span>
                        </div>
                        <div className="h-3 border border-white/10 bg-black/30">
                          <div
                            id={`main-ship-progress-${ship.id}`}
                            data-testid={`main-ship-progress-${ship.id}`}
                            className="h-full bg-transit"
                            style={{ width: `${ship.leg_progress_percent}%` }}
                          />
                        </div>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          </section>

          <section className="border border-white/10 bg-white/[0.03] p-5">
            <p className="text-xs uppercase text-slate-400">{t("main.lines.label")}</p>
            <ul className="mt-3 grid gap-3 md:grid-cols-2">
              {world.lines.map((line) => (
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
                  <p
                    data-testid={`main-line-ships-${line.id}`}
                    className="mt-1 text-xs text-slate-300"
                  >
                    {line.ship_names.length > 0
                      ? t("main.lines.running", { ships: formatList(line.ship_names) })
                      : t("main.lines.no-ship")}
                  </p>
                </li>
              ))}
            </ul>
          </section>

          {!buildOpen && (
            <button
              id="build-fab"
              data-testid="build-fab"
              className="fixed bottom-6 right-6 z-30 border border-accent bg-accent px-5 py-3 font-semibold text-deep shadow-lg hover:brightness-110"
              onClick={openBuild}
              type="button"
            >
              {t("main.build.open")}
            </button>
          )}

          {buildOpen && (
            <BuildView
              engineCatalog={world.engine_catalog}
              payloadCatalog={world.payload_catalog}
              credits={world.credits}
              inDebt={world.in_debt}
              onClose={closeBuild}
            />
          )}
        </>
      ) : (
        <p className="text-slate-300">{t("main.world.loading")}</p>
      )}
    </section>
  );
}

/**
 * The market under the map (MKT-040): for each body that trades the resource,
 * what it makes or uses, its stock and its unit price — all as the backend
 * reports them — and the latest delivery.
 */
function MarketPanel({ market }: { market: MarketView }) {
  const delivery = lastDelivery(market);
  return (
    <section data-testid="main-market" className="border border-white/10 bg-white/[0.03] p-5">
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
            <th scope="col" className="pb-2 text-right font-normal">
              {t("main.market.stock")}
            </th>
            <th scope="col" className="pb-2 text-right font-normal">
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
                <td className="py-2 text-slate-400">{t(flow.key, flow.params)}</td>
                <td className="py-2 text-right text-slate-200">{formatCount(row.stock)}</td>
                <td className="py-2 text-right text-slate-200">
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

/**
 * Save and load, beside the speed control. Loading replaces the running game,
 * so the first click only arms it (SAV-061); the line under the header says
 * what a confirm will do.
 */
function SaveControl({
  canLoad,
  isBusy,
  confirming,
  onConfirming,
  onSave,
  onLoad,
}: {
  canLoad: boolean;
  isBusy: boolean;
  confirming: boolean;
  onConfirming: (confirming: boolean) => void;
  onSave: () => void;
  onLoad: () => void;
}) {
  const button =
    "px-3 py-2 text-sm font-semibold text-slate-300 hover:bg-white/10 disabled:cursor-not-allowed disabled:text-slate-400";
  // Keyboard focus follows the swap between Load and its confirmation: the
  // button that had it is unmounted each time.
  const loadButton = useRef<HTMLButtonElement>(null);
  const confirmButton = useRef<HTMLButtonElement>(null);
  const mounted = useRef(false);
  const owesFocus = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a swap is what `confirming` signals.
  useEffect(() => {
    if (mounted.current) owesFocus.current = true;
    mounted.current = true;
  }, [confirming]);
  // Load comes back disabled while a load is in flight: focus waits for it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: re-run when a button may have become focusable.
  useEffect(() => {
    const target = (confirming ? confirmButton : loadButton).current;
    if (!owesFocus.current || !target || target.disabled) return;
    target.focus();
    owesFocus.current = false;
  }, [confirming, isBusy, canLoad]);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would restyle the header; the group role carries the same meaning.
    <div
      className="flex items-stretch overflow-hidden border border-white/20"
      role="group"
      aria-label={t("main.save.group-label")}
    >
      <button
        id="main-save"
        data-testid="main-save"
        className={button}
        disabled={isBusy}
        onClick={onSave}
        type="button"
      >
        {t("main.save.save")}
      </button>
      {confirming ? (
        <>
          <button
            ref={confirmButton}
            id="main-load-confirm"
            data-testid="main-load-confirm"
            className="bg-accent px-3 py-2 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
            aria-describedby="main-save-status"
            disabled={isBusy}
            onClick={() => {
              onConfirming(false);
              onLoad();
            }}
            type="button"
          >
            {t("main.save.load-confirm")}
          </button>
          <button
            id="main-load-cancel"
            data-testid="main-load-cancel"
            className={button}
            onClick={() => onConfirming(false)}
            type="button"
          >
            {t("main.save.load-cancel")}
          </button>
        </>
      ) : (
        <button
          ref={loadButton}
          id="main-load"
          data-testid="main-load"
          className={button}
          disabled={isBusy || !canLoad}
          onClick={() => onConfirming(true)}
          type="button"
        >
          {t("main.save.load")}
        </button>
      )}
    </div>
  );
}

/**
 * Scrap control with an inline confirm step — scrapping is irreversible and
 * gives no refund (SHB-040), so the first click only arms the action.
 */
function ScrapControl({
  shipId,
  isBusy,
  onScrap,
}: {
  shipId: string;
  isBusy: boolean;
  onScrap: (shipId: string) => void;
}) {
  const [confirming, setConfirming] = useState(false);

  if (!confirming) {
    return (
      <button
        id={`main-scrap-${shipId}`}
        data-testid={`main-scrap-${shipId}`}
        className="border border-white/20 px-4 py-2 font-semibold text-slate-300 disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
        disabled={isBusy}
        onClick={() => setConfirming(true)}
        type="button"
      >
        {t("main.ship.scrap")}
      </button>
    );
  }

  return (
    <>
      <button
        id={`main-scrap-confirm-${shipId}`}
        data-testid={`main-scrap-confirm-${shipId}`}
        className="border border-loss/60 bg-loss/10 px-4 py-2 font-semibold text-loss disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
        disabled={isBusy}
        onClick={() => {
          onScrap(shipId);
          setConfirming(false);
        }}
        type="button"
      >
        {t("main.ship.scrap-confirm")}
      </button>
      <button
        id={`main-scrap-cancel-${shipId}`}
        data-testid={`main-scrap-cancel-${shipId}`}
        className="border border-white/20 px-4 py-2 font-semibold text-slate-300"
        onClick={() => setConfirming(false)}
        type="button"
      >
        {t("main.ship.scrap-cancel")}
      </button>
    </>
  );
}
