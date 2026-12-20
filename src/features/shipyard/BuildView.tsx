import type { EngineSpec, PayloadSpec } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { withCapabilities } from "@/infra/i18n/capabilities";
import { formatCredits } from "@/ui/format/credits";
import { useEffect, useRef } from "react";
import { type BlockOption, BlockSlot } from "./BlockSlot";
import { useShipyard } from "./useShipyard";

interface BuildViewProps {
  engineCatalog: EngineSpec[];
  payloadCatalog: PayloadSpec[];
  credits: number;
  /** Whether the world reports the player in debt (SHB-071). */
  inDebt: boolean;
  /** Return to the standard view and resume the prior speed (cancel or built). */
  onClose: () => void;
}

/** An engine as the builder offers it, with the capabilities it gives (SHB-070). */
function engineOption(engine: EngineSpec): BlockOption {
  const label = t("shipyard.builder.engine-option", {
    brand: engine.brand,
    model: engine.model,
    mark: engine.mark,
    power: engine.power,
  });
  return { id: engine.id, label: withCapabilities(label, engine.capabilities) };
}

function payloadOption(payload: PayloadSpec): BlockOption {
  return {
    id: payload.id,
    label: t("shipyard.builder.payload-option", {
      type: t(`common.payload.${payload.payload_type}`),
      size: payload.size,
      capacity: payload.capacity,
    }),
  };
}

/**
 * Full-view ship builder (SHB-060): the game is paused while open. Pick the
 * payload + engine blocks (click a rectangle → choose), watch the
 * backend-derived characteristics (SHB-017) fill in, then Build when affordable
 * (SHB-061) or Cancel. Both exits report the build was left (SHB-066) via `onClose`.
 */
export function BuildView({
  engineCatalog,
  payloadCatalog,
  credits,
  inDebt,
  onClose,
}: BuildViewProps) {
  const {
    engineId,
    payloadId,
    selectEngine,
    selectPayload,
    preview,
    reason,
    canBuild,
    isBusy,
    failure,
    build,
  } = useShipyard(credits);

  const confirm = async () => {
    if (await build()) onClose();
  };

  // Move focus into the overlay on open, and let Escape cancel — a full focus
  // trap is deferred (#73).
  const dialogRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    dialogRef.current?.focus();
  }, []);

  return (
    <div
      ref={dialogRef}
      id="shipyard-build-view"
      tabIndex={-1}
      className="fixed inset-0 z-40 flex flex-col bg-deep/95 px-6 py-8 outline-none backdrop-blur"
      role="dialog"
      aria-modal="true"
      aria-label={t("shipyard.builder.title")}
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose();
      }}
    >
      <header className="flex items-end justify-between border-b border-white/10 pb-5">
        <h1 className="text-3xl font-bold">{t("shipyard.builder.title")}</h1>
        <div className="rounded border border-white/20 px-4 py-2 text-right">
          <p className="text-xs uppercase text-slate-400">{t("main.credits.label")}</p>
          <p
            id="build-credits"
            className={`text-2xl font-bold ${inDebt ? "text-loss" : "text-slate-100"}`}
          >
            {formatCredits(credits)}
          </p>
        </div>
      </header>

      <div className="mt-8 grid flex-1 content-start gap-8 md:grid-cols-2">
        {/* The ship: payload stacked on engine. */}
        <section className="mx-auto flex w-full max-w-sm flex-col gap-2">
          <BlockSlot
            kind="payload"
            title={t("shipyard.builder.payload-label")}
            emptyLabel={t("shipyard.builder.choose-payload")}
            options={payloadCatalog.map(payloadOption)}
            selectedId={payloadId}
            onSelect={selectPayload}
          />
          <BlockSlot
            kind="engine"
            title={t("shipyard.builder.engine-label")}
            emptyLabel={t("shipyard.builder.choose-engine")}
            options={engineCatalog.map(engineOption)}
            selectedId={engineId}
            onSelect={selectEngine}
          />
        </section>

        {/* Characteristics, upper-right. */}
        <aside className="md:justify-self-end md:text-right">
          <p className="text-xs font-semibold uppercase tracking-wide text-slate-400">
            {t("shipyard.builder.characteristics")}
          </p>
          {preview ? (
            <dl data-testid="build-characteristics" className="mt-3 grid gap-1 text-sm">
              <Stat label={t("shipyard.builder.speed")} value={preview.speed.toString()} />
              <Stat label={t("shipyard.builder.capacity")} value={preview.capacity.toString()} />
              <Stat
                label={t("shipyard.builder.build-cost")}
                value={formatCredits(preview.build_cost)}
              />
              <Stat
                label={t("shipyard.builder.maintenance")}
                value={formatCredits(preview.maintenance_per_tick)}
              />
              <Stat
                label={t("shipyard.builder.fuel")}
                value={formatCredits(preview.fuel_per_leg)}
              />
            </dl>
          ) : (
            <p className="mt-3 text-sm text-slate-400">{t("shipyard.builder.empty-prompt")}</p>
          )}
        </aside>
      </div>

      {failure && (
        <p role="alert" className="mt-4 text-sm text-loss">
          {t(failure.key, failure.params)}
        </p>
      )}

      <footer className="mt-6 flex items-center justify-between border-t border-white/10 pt-5">
        <button
          id="build-cancel"
          data-testid="build-cancel"
          className="border border-white/20 px-5 py-2 font-semibold text-slate-200 hover:bg-white/10"
          onClick={onClose}
          type="button"
        >
          {t("shipyard.builder.cancel")}
        </button>
        <div className="flex items-center gap-3">
          {reason && (
            <span data-testid="build-reason" className="text-xs text-slate-400">
              {t(reason)}
            </span>
          )}
          <button
            id="build-confirm"
            data-testid="build-confirm"
            className="border border-accent bg-accent px-6 py-2 font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-400"
            disabled={!canBuild || isBusy}
            onClick={() => void confirm()}
            type="button"
          >
            {t("shipyard.builder.build")}
          </button>
        </div>
      </footer>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-6 border-b border-white/5 py-0.5">
      <dt className="text-slate-400">{label}</dt>
      <dd className="font-mono text-slate-100">{value}</dd>
    </div>
  );
}
