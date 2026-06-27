import {
  type BuildPreview,
  type WorldSnapshot,
  buildShip,
  previewBuild,
} from "@/infra/gateway/world";
import { logger } from "@/infra/logger";
import { useCallback, useEffect, useState } from "react";

/**
 * Why the Build control is blocked, as an i18n key (SHB-061). `null` means the
 * build is allowed. Pure mapping — the component renders `t(reason)`, it never
 * inspects the raw figures.
 */
export function buildBlockReason(
  engineId: string | null,
  payloadId: string | null,
  preview: BuildPreview | null,
  credits: number,
): string | null {
  if (!engineId || !payloadId) return "shipyard.builder.choose-blocks";
  if (!preview) return null;
  if (preview.build_cost > credits) return "shipyard.builder.unaffordable";
  return null;
}

/**
 * Builder selection + live preview state (SHB-060). `onBuilt` receives the
 * post-build snapshot so the parent view can refresh credits + fleet.
 */
export function useShipyard(credits: number, onBuilt: (snapshot: WorldSnapshot) => void) {
  const [engineId, setEngineId] = useState<string | null>(null);
  const [payloadId, setPayloadId] = useState<string | null>(null);
  const [preview, setPreview] = useState<BuildPreview | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Refetch the derived preview whenever a complete pair is selected (SHB-017).
  useEffect(() => {
    if (!engineId || !payloadId) {
      setPreview(null);
      return;
    }
    let isCurrent = true;
    void previewBuild(engineId, payloadId)
      .then((next) => {
        if (isCurrent) setPreview(next);
      })
      .catch((error: unknown) => {
        if (isCurrent) {
          setPreview(null);
          setErrorMessage(error instanceof Error ? error.message : String(error));
          logger.error("shipyard preview failed", { error: String(error) });
        }
      });
    return () => {
      isCurrent = false;
    };
  }, [engineId, payloadId]);

  const reason = buildBlockReason(engineId, payloadId, preview, credits);
  const canBuild = reason === null && !isBusy;

  const build = useCallback(async () => {
    if (!engineId || !payloadId || isBusy) return;
    setIsBusy(true);
    setErrorMessage(null);
    try {
      const snapshot = await buildShip(engineId, payloadId);
      onBuilt(snapshot);
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setIsBusy(false);
    }
  }, [engineId, payloadId, isBusy, onBuilt]);

  return {
    engineId,
    payloadId,
    selectEngine: setEngineId,
    selectPayload: setPayloadId,
    preview,
    reason,
    canBuild,
    isBusy,
    errorMessage,
    build,
  };
}
