import { BuildView } from "@/features/shipyard";
import type { ShipView, SimSpeed } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { useEffect, useRef, useState } from "react";
import {
  SIM_SPEEDS,
  blockerParams,
  blockerReason,
  eligibilityFor,
  formatCredits,
  lineName,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
  useMainState,
} from "./useMainState";

/** The line a ship is currently running, if any (Loading / InTransit). */
function assignedLineId(shipState: ShipView["state"]): string | null {
  return shipState.kind === "IdleAtBody" ? null : shipState.line_id;
}

export function Main() {
  const {
    world,
    errorMessage,
    isBusy,
    simSpeed,
    refresh,
    setSpeed,
    assignToLine,
    unassign,
    scrap,
  } = useMainState();

  // Build view: opening pauses the sim (SHB-064); exiting (cancel or built)
  // restores the speed the player had before opening (SHB-065).
  const [buildOpen, setBuildOpen] = useState(false);
  const resumeSpeed = useRef<SimSpeed>("pause");
  const openBuild = () => {
    resumeSpeed.current = simSpeed;
    void setSpeed("pause");
    setBuildOpen(true);
  };
  const closeBuild = () => {
    setBuildOpen(false);
    void setSpeed(resumeSpeed.current);
  };

  useEffect(() => {
    let isMounted = true;
    logger.info("main mounted");
    void refresh(() => isMounted);
    return () => {
      isMounted = false;
    };
  }, [refresh]);

  // Single active ship (v0.1.0): line assignment targets the first ship; extra
  // built ships sit idle as reserves until earlier ones are scrapped.
  const activeShipId = world?.ships[0]?.id ?? null;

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
          <div
            className="flex items-stretch overflow-hidden border border-white/20"
            role="radiogroup"
            aria-label={t("main.simulation.speed-label")}
          >
            {SIM_SPEEDS.map((option) => (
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

          <section className="border border-white/10 bg-white/[0.03] p-5">
            <p className="text-xs uppercase text-slate-400">{t("main.fleet.label")}</p>
            <ul className="mt-3 grid gap-3">
              {world.ships.map((ship) => {
                const assignedLine = assignedLineId(ship.state);
                const isIdle = ship.state.kind === "IdleAtBody";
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
                          <span
                            aria-label={ship.engine.tier}
                            className="ml-2 border border-accent/40 px-2 py-0.5 text-xs font-mono uppercase text-accent"
                          >
                            {ship.engine.tier}
                          </span>
                        </h3>
                        <dl className="mt-2 grid gap-x-6 gap-y-1 text-sm text-slate-300 sm:grid-cols-3">
                          <div>
                            <dt className="text-xs uppercase text-slate-500">
                              {t("main.ship.engine")}
                            </dt>
                            <dd>{shipEngineLabel(ship)}</dd>
                          </div>
                          <div>
                            <dt className="text-xs uppercase text-slate-500">
                              {t("main.ship.payload")}
                            </dt>
                            <dd>{shipPayloadLabel(ship)}</dd>
                          </div>
                          <div>
                            <dt className="text-xs uppercase text-slate-500">
                              {t("main.ship.age", { age: ship.engine.age })}
                            </dt>
                            <dd
                              data-testid={`main-ship-status-${ship.id}`}
                              className="text-slate-300"
                            >
                              {assignedLine && (
                                <span className="text-accent">
                                  {lineName(world, assignedLine)} —{" "}
                                </span>
                              )}
                              {shipStatus(world, ship)}
                            </dd>
                          </div>
                        </dl>
                      </div>

                      <div className="flex items-center gap-3">
                        {assignedLine ? (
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
                        ) : (
                          isIdle && (
                            <ScrapControl shipId={ship.id} isBusy={isBusy} onScrap={scrap} />
                          )
                        )}
                      </div>
                    </div>

                    {ship.state.kind === "InTransit" && (
                      <div className="mt-4">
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
                  </li>
                );
              })}
            </ul>
          </section>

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
                      disabled={isBusy || !eligibility?.eligible || !activeShipId}
                      onClick={() => activeShipId && assignToLine(activeShipId, line.id)}
                      type="button"
                    >
                      {t("main.lines.assign")}
                    </button>
                  </li>
                );
              })}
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
        className="border border-white/20 px-4 py-2 font-semibold text-slate-300 disabled:cursor-not-allowed disabled:opacity-50"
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
        className="border border-red-400/60 bg-red-950/40 px-4 py-2 font-semibold text-red-100 disabled:cursor-not-allowed disabled:opacity-50"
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
