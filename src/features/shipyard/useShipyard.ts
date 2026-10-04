import { type Failure, failureOf } from "@/infra/gateway/refusal";
import {
  type BuildBlocker,
  type BuildPreview,
  buildShip,
  previewBuild,
} from "@/infra/gateway/world";
import { logger } from "@/infra/logger";
import { useCallback, useEffect, useState } from "react";

/** Pure presenter: backend build blocker → i18n key (F27). */
function blockerReason(blocker: BuildBlocker): string {
  switch (blocker.kind) {
    case "insufficient-credits":
      return "shipyard.builder.unaffordable";
  }
}

/**
 * Why the Build control is blocked, as an i18n key (SHB-061). `null` means the
 * build is allowed. Whether the candidate can be built is the backend's verdict
 * (`preview.blocker`); this only maps it, and reports a missing selection.
 */
export function buildBlockReason(
  engineId: string | null,
  payloadId: string | null,
  preview: BuildPreview | null,
): string | null {
  if (!engineId || !payloadId) return "shipyard.builder.choose-blocks";
  if (!preview?.blocker) return null;
  return blockerReason(preview.blocker);
}

/**
 * Builder selection + live preview state (SHB-060). A successful build is
 * acknowledged here; the resulting world (new credits + fleet) arrives via the
 * backend world stream (ENG-014), so there is no snapshot to thread back.
 */
export function useShipyard(credits: number) {
  const [engineId, setEngineId] = useState<string | null>(null);
  const [payloadId, setPayloadId] = useState<string | null>(null);
  const [preview, setPreview] = useState<BuildPreview | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);

  // Refetch the derived preview whenever a complete pair is selected (SHB-017)
  // and whenever the credits change, so the backend's verdict (SHB-017) follows
  // the wallet. `credits` is only a trigger: nothing here reads its value.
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
          setFailure(failureOf(error));
          logger.error("shipyard preview failed", { error: String(error) });
        }
      });
    return () => {
      isCurrent = false;
    };
  }, [engineId, payloadId, credits]);

  const reason = buildBlockReason(engineId, payloadId, preview);
  // Building waits for the backend's verdict: no preview, no build.
  const canBuild = preview !== null && reason === null && !isBusy;

  // Returns whether the build succeeded, so the caller (BuildView) can close
  // the overlay only on success and keep it open with the error otherwise.
  const build = useCallback(async (): Promise<boolean> => {
    if (!engineId || !payloadId || isBusy) return false;
    setIsBusy(true);
    setFailure(null);
    try {
      await buildShip(engineId, payloadId);
      return true;
    } catch (error) {
      setFailure(failureOf(error));
      logger.error("shipyard build failed", { error: String(error) });
      return false;
    } finally {
      setIsBusy(false);
    }
  }, [engineId, payloadId, isBusy]);

  return {
    engineId,
    payloadId,
    selectEngine: setEngineId,
    selectPayload: setPayloadId,
    preview,
    reason,
    canBuild,
    isBusy,
    failure,
    build,
  };
}
