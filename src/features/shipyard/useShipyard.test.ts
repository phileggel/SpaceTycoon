import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  previewBuild: vi.fn(),
  buildShip: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { BuildPreview } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { buildBlockReason, useShipyard } from "./useShipyard";

const PREVIEW: BuildPreview = {
  speed: 1,
  capacity: 10,
  build_cost: 570000,
  maintenance_per_tick: 25,
  fuel_per_leg: 200,
};

beforeEach(() => vi.clearAllMocks());

// ── buildBlockReason (pure) ───────────────────────────────────────────────

describe("buildBlockReason", () => {
  it("asks for both blocks when a selection is missing", () => {
    expect(buildBlockReason(null, null, null, 1_000_000)).toBe("shipyard.builder.choose-blocks");
    expect(buildBlockReason("e", null, null, 1_000_000)).toBe("shipyard.builder.choose-blocks");
  });

  it("returns null while the preview is still loading", () => {
    expect(buildBlockReason("e", "p", null, 0)).toBeNull();
  });

  it("blocks as unaffordable when build cost exceeds credits", () => {
    expect(buildBlockReason("e", "p", PREVIEW, 100)).toBe("shipyard.builder.unaffordable");
  });

  it("allows the build when credits cover the cost", () => {
    expect(buildBlockReason("e", "p", PREVIEW, 570000)).toBeNull();
  });
});

// ── useShipyard (hook) ────────────────────────────────────────────────────

describe("useShipyard", () => {
  it("fetches the preview once both blocks are selected", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.preview).toEqual(PREVIEW));
    expect(gateway.previewBuild).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
    expect(result.current.canBuild).toBe(true);
  });

  it("does not fetch a preview until both blocks are chosen", () => {
    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
    });
    expect(gateway.previewBuild).not.toHaveBeenCalled();
    expect(result.current.preview).toBeNull();
  });

  it("build() forwards both block ids to the gateway", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockResolvedValue(undefined);

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });
    await waitFor(() => expect(result.current.canBuild).toBe(true));

    let built: boolean | undefined;
    await act(async () => {
      built = await result.current.build();
    });

    expect(built).toBe(true);
    expect(gateway.buildShip).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
    expect(result.current.errorMessage).toBeNull();
  });

  it("blocks the build and surfaces the reason when unaffordable", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);

    const { result } = renderHook(() => useShipyard(100));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.preview).toEqual(PREVIEW));
    expect(result.current.canBuild).toBe(false);
    expect(result.current.reason).toBe("shipyard.builder.unaffordable");
  });

  it("surfaces an error message when the preview fetch rejects", async () => {
    vi.mocked(gateway.previewBuild).mockRejectedValue(new Error("EngineNotFound"));

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("warp");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.errorMessage).toBe("EngineNotFound"));
    expect(result.current.preview).toBeNull();
  });

  it("captures the error message when build rejects", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockRejectedValue(new Error("InsufficientCredits"));

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });
    await waitFor(() => expect(result.current.canBuild).toBe(true));

    let built: boolean | undefined;
    await act(async () => {
      built = await result.current.build();
    });

    expect(built).toBe(false);
    expect(result.current.errorMessage).toBe("InsufficientCredits");
  });
});
