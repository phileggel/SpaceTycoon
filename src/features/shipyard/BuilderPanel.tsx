import type { EngineSpec, PayloadSpec, WorldSnapshot } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { formatCredits } from "@/ui/format/credits";
import { useState } from "react";
import { useShipyard } from "./useShipyard";

interface BuilderPanelProps {
  engineCatalog: EngineSpec[];
  payloadCatalog: PayloadSpec[];
  credits: number;
  onBuilt: (snapshot: WorldSnapshot) => void;
}

function engineLabel(engine: EngineSpec): string {
  return `${engine.brand} ${engine.model} ${engine.mark} · power ${engine.power}`;
}

function payloadLabel(payload: PayloadSpec): string {
  return t("shipyard.builder.payload-option", {
    type: t(`common.payload.${payload.payload_type}`),
    size: payload.size,
    capacity: payload.capacity,
  });
}

/**
 * Inline ship builder (SHB-060): pick an engine + payload, see the
 * backend-derived preview (SHB-017), and build when affordable (SHB-061).
 */
export function BuilderPanel({
  engineCatalog,
  payloadCatalog,
  credits,
  onBuilt,
}: BuilderPanelProps) {
  const [isOpen, setIsOpen] = useState(false);
  const {
    engineId,
    payloadId,
    selectEngine,
    selectPayload,
    preview,
    reason,
    canBuild,
    errorMessage,
    build,
  } = useShipyard(credits, onBuilt);

  return (
    <section className="border border-white/10 bg-white/[0.03] p-5">
      <button
        id="shipyard-toggle"
        data-testid="shipyard-toggle"
        className="text-xs font-semibold uppercase tracking-wide text-accent"
        aria-expanded={isOpen}
        onClick={() => setIsOpen((open) => !open)}
        type="button"
      >
        {t("shipyard.builder.toggle")} {isOpen ? "▾" : "▸"}
      </button>

      {isOpen && (
        <div className="mt-4 grid gap-4">
          <div className="grid gap-3 md:grid-cols-2">
            <label className="flex flex-col gap-1 text-sm">
              <span className="text-xs uppercase text-slate-400">
                {t("shipyard.builder.engine-label")}
              </span>
              <select
                id="shipyard-engine"
                data-testid="shipyard-engine"
                aria-label={t("shipyard.builder.engine-label")}
                className="border border-white/20 bg-black/30 px-3 py-2"
                value={engineId ?? ""}
                onChange={(event) => selectEngine(event.target.value || null)}
              >
                <option value="">{t("shipyard.builder.choose-engine")}</option>
                {engineCatalog.map((engine) => (
                  <option key={engine.id} value={engine.id}>
                    {engineLabel(engine)}
                  </option>
                ))}
              </select>
            </label>

            <label className="flex flex-col gap-1 text-sm">
              <span className="text-xs uppercase text-slate-400">
                {t("shipyard.builder.payload-label")}
              </span>
              <select
                id="shipyard-payload"
                data-testid="shipyard-payload"
                aria-label={t("shipyard.builder.payload-label")}
                className="border border-white/20 bg-black/30 px-3 py-2"
                value={payloadId ?? ""}
                onChange={(event) => selectPayload(event.target.value || null)}
              >
                <option value="">{t("shipyard.builder.choose-payload")}</option>
                {payloadCatalog.map((payload) => (
                  <option key={payload.id} value={payload.id}>
                    {payloadLabel(payload)}
                  </option>
                ))}
              </select>
            </label>
          </div>

          {preview ? (
            <dl
              data-testid="shipyard-preview"
              className="grid grid-cols-2 gap-x-6 gap-y-1 text-sm md:grid-cols-3"
            >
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
            <p className="text-sm text-slate-400">{t("shipyard.builder.empty-prompt")}</p>
          )}

          {errorMessage && (
            <p role="alert" className="text-sm text-red-200">
              {errorMessage}
            </p>
          )}

          <div className="flex items-center gap-3">
            <button
              id="shipyard-build"
              data-testid="shipyard-build"
              className="border border-accent bg-accent px-4 py-2 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-500"
              disabled={!canBuild}
              onClick={() => void build()}
              type="button"
            >
              {t("shipyard.builder.build")}
            </button>
            {reason && (
              <span data-testid="shipyard-build-reason" className="text-xs text-slate-500">
                {t(reason)}
              </span>
            )}
          </div>
        </div>
      )}
    </section>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-2 border-b border-white/5 py-0.5">
      <dt className="text-slate-400">{label}</dt>
      <dd className="font-mono text-slate-100">{value}</dd>
    </div>
  );
}
