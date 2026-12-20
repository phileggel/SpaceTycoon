import type { FleetShip } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { capabilityNames } from "@/infra/i18n/capabilities";
import { type ReactNode, useState } from "react";
import {
  blockerParams,
  blockerReason,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
} from "../useMainState";
import { useInSight } from "./useInSight";

/**
 * How each ship state is marked: its colour (docs/asset-pipeline.md § Palette),
 * and a sign so that the colour never says it alone.
 */
const STATE_MARK: Record<FleetShip["activity"]["kind"], { sign: string; colour: string }> = {
  idle: { sign: "■", colour: "text-idle" },
  loading: { sign: "◆", colour: "text-loading" },
  "in-transit": { sign: "▶", colour: "text-transit" },
};

/**
 * The fleet: one row per ship, with what it is, what it is doing and its
 * action, always at the top right of the row (LIN-068).
 */
export function FleetPanel({
  ships,
  resourceName,
  isBusy,
  onAssign,
  onUnassign,
  onScrap,
  chosenId,
  onChoose,
}: {
  ships: FleetShip[];
  /** What a hold carries. */
  resourceName: string;
  isBusy: boolean;
  onAssign: (shipId: string, lineId: string) => void;
  onUnassign: (shipId: string) => void;
  onScrap: (shipId: string) => void;
  chosenId: string | null;
  onChoose: (shipId: string | null) => void;
}) {
  return (
    <ul>
      {ships.map((ship) => {
        const mark = STATE_MARK[ship.activity.kind];
        const chosen = ship.id === chosenId;
        return (
          <ShipRow key={ship.id} id={ship.id} chosen={chosen}>
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1 text-sm text-slate-300">
                <h3 className="font-semibold text-slate-100">
                  <button
                    id={`main-ship-choose-${ship.id}`}
                    data-testid={`main-ship-choose-${ship.id}`}
                    className="hover:underline"
                    aria-pressed={chosen}
                    onClick={() => onChoose(chosen ? null : ship.id)}
                    type="button"
                  >
                    {ship.name}
                  </button>
                  {ship.capabilities.map((capability) => (
                    <span
                      key={capability}
                      id={`main-ship-capability-${ship.id}-${capability}`}
                      data-testid={`main-ship-capability-${ship.id}-${capability}`}
                      className="ml-2 text-xs font-normal text-slate-400"
                    >
                      {capabilityNames([capability])}
                    </span>
                  ))}
                </h3>
                <div data-testid={`main-ship-status-${ship.id}`}>
                  <p className={`font-semibold ${mark.colour}`}>
                    <span aria-hidden="true">{mark.sign}</span> {shipStatus(ship)}
                  </p>
                  {ship.line_name && <p>{ship.line_name}</p>}
                  {ship.cargo_units !== null && (
                    <p data-testid={`main-ship-cargo-${ship.id}`}>
                      {t("main.ship.carrying", {
                        units: ship.cargo_units,
                        resource: resourceName,
                      })}
                    </p>
                  )}
                </div>
              </div>
              <div
                data-testid={`main-ship-action-${ship.id}`}
                className="flex w-28 shrink-0 flex-col gap-2"
              >
                {ship.can_unassign && (
                  <button
                    id={`main-unassign-${ship.id}`}
                    data-testid={`main-unassign-${ship.id}`}
                    className="w-full border border-white/20 py-1.5 text-sm font-semibold text-slate-100 disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
                    disabled={isBusy}
                    onClick={() => onUnassign(ship.id)}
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
                    className="text-right text-xs text-slate-400"
                  >
                    {t("main.lines.parking")}
                  </p>
                )}
                {ship.can_scrap && (
                  <ScrapControl shipId={ship.id} isBusy={isBusy} onScrap={onScrap} />
                )}
              </div>
            </div>
            <dl className="mt-1 text-xs text-slate-400">
              <dt className="sr-only">{t("main.ship.engine")}</dt>
              <dd>{shipEngineLabel(ship)}</dd>
              <dt className="sr-only">{t("main.ship.payload")}</dt>
              <dd>
                {shipPayloadLabel(ship)} · {t("main.ship.age", { age: ship.engine.age })}
              </dd>
            </dl>
            {ship.activity.kind === "in-transit" && (
              <div className="mt-2 flex items-center gap-2 text-xs text-slate-300">
                <div
                  role="progressbar"
                  aria-label={t("main.ship.progress")}
                  aria-valuenow={ship.leg_progress_percent}
                  className="h-1.5 flex-1 bg-black/40"
                >
                  <div
                    id={`main-ship-progress-${ship.id}`}
                    data-testid={`main-ship-progress-${ship.id}`}
                    className="h-full bg-transit"
                    style={{ width: `${ship.leg_progress_percent}%` }}
                  />
                </div>
                <span>
                  {ship.activity.progress_ticks} / {ship.activity.duration_ticks}
                </span>
              </div>
            )}
            {ship.line_options.length > 0 && (
              <div data-testid={`main-assign-row-${ship.id}`} className="mt-2">
                <p id={`main-assign-label-${ship.id}`} className="text-xs uppercase text-slate-400">
                  {t("main.ship.assign-to")}
                </p>
                <ul
                  aria-labelledby={`main-assign-label-${ship.id}`}
                  className="mt-1 flex flex-wrap gap-2"
                >
                  {ship.line_options.map((option) => (
                    <li key={option.line_id}>
                      <button
                        id={`main-assign-${ship.id}-${option.line_id}`}
                        data-testid={`main-assign-${ship.id}-${option.line_id}`}
                        className="border border-accent bg-accent px-2 py-1 text-xs font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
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
                        onClick={() => onAssign(ship.id, option.line_id)}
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
          </ShipRow>
        );
      })}
    </ul>
  );
}

/** A ship's row, marked and in sight when the ship is chosen (LIN-073). */
function ShipRow({ id, chosen, children }: { id: string; chosen: boolean; children: ReactNode }) {
  return (
    <li
      ref={useInSight<HTMLLIElement>(chosen)}
      id={`main-ship-${id}`}
      data-testid={`main-ship-${id}`}
      className={`border-b border-l-4 border-b-white/10 py-3 pr-4 pl-3 ${
        chosen ? "border-l-accent bg-accent/10" : "border-l-transparent"
      }`}
    >
      {children}
    </li>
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
        className="border border-white/20 w-full py-1.5 text-sm font-semibold text-slate-300 disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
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
        className="border border-loss/60 bg-loss/10 w-full py-1.5 text-sm font-semibold text-loss disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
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
        className="border border-white/20 w-full py-1.5 text-sm font-semibold text-slate-300"
        onClick={() => setConfirming(false)}
        type="button"
      >
        {t("main.ship.scrap-cancel")}
      </button>
    </>
  );
}
