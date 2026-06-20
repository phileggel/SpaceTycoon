import type { Ship } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { useEffect } from "react";
import {
  blockerParams,
  blockerReason,
  eligibilityFor,
  formatCredits,
  lineName,
  shipStatus,
  useMainState,
} from "./useMainState";

const PLAYER_SHIP_ID = "ship1";

/** The line a ship is currently running, if any (Loading / InTransit). */
function assignedLineId(shipState: Ship["state"]): string | null {
  return shipState.kind === "IdleAtBody" ? null : shipState.line_id;
}

export function Main() {
  const { world, errorMessage, isBusy, refresh, tick, assignToLine, unassign } = useMainState();

  useEffect(() => {
    let isMounted = true;
    logger.info("main mounted");
    void refresh(() => isMounted);
    return () => {
      isMounted = false;
    };
  }, [refresh]);

  const ship = world?.ships[0];
  const lineId = ship ? assignedLineId(ship.state) : null;

  return (
    <section className="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8">
      <header className="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-5">
        <div>
          <p className="text-sm font-semibold uppercase tracking-wide text-accent">
            {t("shell.app.subtitle")}
          </p>
          <h1 className="mt-1 text-3xl font-bold">{t("shell.app.title")}</h1>
        </div>
        <div className="flex items-stretch gap-3">
          <div className="rounded border border-accent/40 px-4 py-2 text-right">
            <p className="text-xs uppercase text-slate-400">{t("main.credits.label")}</p>
            <p className="text-2xl font-bold text-accent">
              {world ? formatCredits(world.credits) : "-"}
            </p>
          </div>
          <div className="rounded border border-accent/40 px-4 py-2 text-right">
            <p className="text-xs uppercase text-slate-400">{t("main.tick.label")}</p>
            <p className="text-2xl font-bold text-accent">{world?.tick ?? "-"}</p>
          </div>
        </div>
      </header>

      {errorMessage && (
        <p
          role="alert"
          className="border border-red-400/60 bg-red-950/40 px-4 py-3 text-sm text-red-100"
        >
          {errorMessage}
        </p>
      )}

      {world ? (
        <>
          <div className="grid gap-4 md:grid-cols-3">
            {world.bodies.map((body) => (
              <section key={body.id} className="border border-white/10 bg-white/[0.03] p-4">
                <p className="text-xs uppercase text-slate-400">{t("main.body.label")}</p>
                <h2 className="mt-1 text-xl font-semibold">{body.name}</h2>
                <p className="mt-3 font-mono text-sm text-slate-400">{body.id}</p>
              </section>
            ))}
          </div>

          {ship && (
            <section className="border border-white/10 bg-white/[0.03] p-5">
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div>
                  <p className="text-xs uppercase text-slate-400">{t("main.ship.label")}</p>
                  <h2 className="mt-1 text-2xl font-semibold">
                    {ship.name}
                    <span
                      aria-label={ship.class}
                      className="ml-2 border border-accent/40 px-2 py-0.5 text-xs font-mono uppercase text-accent"
                    >
                      {ship.class}
                    </span>
                  </h2>
                  <p data-testid="main-ship-status" className="mt-2 text-slate-300">
                    {lineId && (
                      <>
                        <span className="text-accent">{lineName(world, lineId)}</span>
                        {" — "}
                      </>
                    )}
                    {shipStatus(world, ship)}
                  </p>
                </div>

                <div className="flex items-center gap-3">
                  {lineId && (
                    <button
                      id={`main-unassign-${ship.id}`}
                      data-testid={`main-unassign-${ship.id}`}
                      className="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:opacity-50"
                      disabled={isBusy}
                      onClick={() => unassign(ship.id)}
                      type="button"
                    >
                      {t("main.lines.unassign")}
                    </button>
                  )}
                  <button
                    id="simulation-advance-tick"
                    className="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:opacity-50"
                    disabled={isBusy}
                    onClick={() => tick()}
                    type="button"
                  >
                    {t("main.ship.advance-tick")}
                  </button>
                </div>
              </div>

              {ship.state.kind === "InTransit" && (
                <div className="mt-6">
                  <div className="mb-2 flex justify-between text-sm text-slate-300">
                    <span>{t("main.ship.progress")}</span>
                    <span>
                      {ship.state.progress_ticks} / {ship.state.duration_ticks}
                    </span>
                  </div>
                  <div className="h-3 border border-white/10 bg-black/30">
                    <div
                      className="h-full bg-accent"
                      style={{
                        width: `${(ship.state.progress_ticks / ship.state.duration_ticks) * 100}%`,
                      }}
                    />
                  </div>
                </div>
              )}
            </section>
          )}

          <section className="border border-white/10 bg-white/[0.03] p-5">
            <p className="text-xs uppercase text-slate-400">{t("main.lines.label")}</p>
            <ul className="mt-3 grid gap-3 md:grid-cols-2">
              {world.lines.map((line) => {
                const eligibility = eligibilityFor(world, line.id);
                const blocker = eligibility?.blocker ?? null;
                return (
                  <li
                    key={line.id}
                    className="flex flex-wrap items-center justify-between gap-3 border border-white/10 p-3"
                  >
                    <div>
                      <p className="font-semibold">{line.name}</p>
                      <p className="mt-1 font-mono text-xs text-slate-400">
                        {t("main.lines.legs", { count: line.route_ids.length })}
                      </p>
                      {blocker && (
                        <p
                          data-testid={`main-blocker-reason-${line.id}`}
                          className="mt-1 text-xs text-slate-500"
                        >
                          {t(blockerReason(blocker), blockerParams(world, blocker))}
                        </p>
                      )}
                    </div>
                    <button
                      id={`main-assign-${line.id}`}
                      data-testid={`main-assign-${line.id}`}
                      className="border border-accent bg-accent px-3 py-1.5 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-500"
                      disabled={isBusy || !eligibility?.eligible}
                      onClick={() => assignToLine(PLAYER_SHIP_ID, line.id)}
                      type="button"
                    >
                      {t("main.lines.assign")}
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        </>
      ) : (
        <p className="text-slate-300">{t("main.world.loading")}</p>
      )}
    </section>
  );
}
