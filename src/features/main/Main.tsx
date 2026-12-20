import { BuildView } from "@/features/shipyard";
import { type Chosen, SpaceCanvas } from "@/features/space_view";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { useEffect, useRef, useState } from "react";
import { FleetPanel } from "./side_panel/FleetPanel";
import { LinesPanel } from "./side_panel/LinesPanel";
import { MarketPanel } from "./side_panel/MarketPanel";
import { SidePanel, type Tab } from "./side_panel/SidePanel";
import { formatCredits, loadWarning, saveSlotStatus, useMainState } from "./useMainState";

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
  const [tab, setTab] = useState<Tab>("fleet");
  // What the player chose, on the map or in the panel (LIN-072, LIN-074).
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const choose = (next: Chosen | null) => {
    setChosen(next);
    if (next) setTab(next.kind === "body" ? "market" : "fleet");
  };
  const openBuild = () => {
    void beginBuild();
    setBuildOpen(true);
  };
  // Keyboard focus comes back to the button the build view was opened from.
  const buildButton = useRef<HTMLButtonElement>(null);
  const closeBuild = () => {
    setBuildOpen(false);
    buildButton.current?.focus();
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

  // The line in the bar: what the slot holds, or what a confirmed load will do.
  const saveLine = saveSlot && (confirmingLoad ? loadWarning(saveSlot) : saveSlotStatus(saveSlot));

  return (
    <section className="flex h-screen flex-col overflow-hidden">
      <header className="flex h-16 shrink-0 items-stretch gap-3 border-b border-white/10 px-4 py-2">
        <h1 className="mr-auto self-center text-xl font-bold">{t("shell.app.title")}</h1>
        {saveLine && (
          <p
            id="main-save-status"
            data-testid="main-save-status"
            role="status"
            className="max-w-56 self-center text-right text-xs text-slate-400"
          >
            {t(saveLine.key, saveLine.params)}
          </p>
        )}
        <div className="flex shrink-0 items-baseline gap-2 self-center">
          <p className="text-xs uppercase text-slate-400">{t("main.credits.label")}</p>
          <p
            id="main-credits"
            className={`text-xl font-bold ${world?.in_debt ? "text-loss" : "text-slate-100"}`}
          >
            {world ? formatCredits(world.credits) : "-"}
          </p>
        </div>
        <div className="flex shrink-0 items-baseline gap-2 self-center">
          <p className="text-xs uppercase text-slate-400">{t("main.tick.label")}</p>
          <p id="main-tick" className="text-xl font-bold text-slate-100">
            {world?.tick ?? "-"}
          </p>
        </div>
        {speeds.length > 0 && (
          <div
            className="flex shrink-0 items-stretch overflow-hidden border border-white/20"
            role="radiogroup"
            aria-label={t("main.simulation.speed-label")}
          >
            {speeds.map((option) => (
              <button
                key={option}
                id={`simulation-speed-${option}`}
                data-testid={`simulation-speed-${option}`}
                className={`px-2.5 py-2 text-sm font-semibold ${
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
            onLoad={() => {
              // Another game: the same id may name another ship (LIN-076).
              setChosen(null);
              load();
            }}
          />
        )}
      </header>

      <div className="flex min-h-0 flex-1">
        <div className="relative min-w-0 flex-1">
          {world ? (
            <SpaceCanvas
              world={world}
              tickPeriodMs={tickPeriodMs}
              chosen={chosen}
              onChoose={choose}
            />
          ) : (
            !failure && <p className="p-4 text-slate-300">{t("main.world.loading")}</p>
          )}
          {/* Not opaque: Chromium blanks the mirror image of an opaque box laid over the canvas. */}
          {failure && (
            <p
              role="alert"
              className="absolute inset-x-4 top-4 border border-loss/60 bg-deep/95 px-4 py-3 text-sm text-loss"
            >
              {t(failure.key, failure.params)}
            </p>
          )}
        </div>

        {world && (
          <SidePanel
            selected={tab}
            onSelect={setTab}
            tabs={{
              fleet: (
                <FleetPanel
                  ships={world.ships}
                  resourceName={world.market.resource_name}
                  isBusy={isBusy}
                  onAssign={assignToLine}
                  onUnassign={unassign}
                  onScrap={scrap}
                  chosenId={chosen?.kind === "ship" ? chosen.id : null}
                  onChoose={(id) => choose(id === null ? null : { kind: "ship", id })}
                />
              ),
              market: (
                <MarketPanel
                  market={world.market}
                  chosenId={chosen?.kind === "body" ? chosen.id : null}
                  onChoose={(id) => choose(id === null ? null : { kind: "body", id })}
                />
              ),
              lines: <LinesPanel lines={world.lines} />,
            }}
            foot={
              <button
                ref={buildButton}
                id="build-fab"
                data-testid="build-fab"
                className="w-full border border-accent bg-accent py-3 font-semibold text-deep hover:brightness-110"
                onClick={openBuild}
                type="button"
              >
                {t("main.build.open")}
              </button>
            }
          />
        )}
      </div>

      {world && buildOpen && (
        <BuildView
          engineCatalog={world.engine_catalog}
          payloadCatalog={world.payload_catalog}
          credits={world.credits}
          inDebt={world.in_debt}
          onClose={closeBuild}
        />
      )}
    </section>
  );
}

/**
 * Save and load, beside the speed control, in fixed places: asking for the
 * confirmation moves nothing else in the bar (SAV-060). Loading replaces the running game,
 * so the first click only arms it (SAV-061); the line beside it says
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
    "whitespace-nowrap px-3 py-2 text-sm font-semibold text-slate-300 hover:bg-white/10 disabled:cursor-not-allowed disabled:text-slate-400";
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
      className="flex shrink-0 items-stretch overflow-hidden border border-white/20"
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
      {/* The load control and its confirmation share one place (SAV-060). */}
      <div className="flex w-48">
        {confirming ? (
          <>
            <button
              ref={confirmButton}
              id="main-load-confirm"
              data-testid="main-load-confirm"
              className="whitespace-nowrap bg-accent px-3 py-2 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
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
            className={`${button} flex-1`}
            disabled={isBusy || !canLoad}
            onClick={() => onConfirming(true)}
            type="button"
          >
            {t("main.save.load")}
          </button>
        )}
      </div>
    </div>
  );
}
