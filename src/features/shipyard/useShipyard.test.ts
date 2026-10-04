import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  previewBuild: vi.fn(),
  buildShip: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import { CommandRefused } from "@/infra/gateway/refusal";
import type { BuildPreview } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { buildBlockReason, useShipyard } from "./useShipyard";

const PREVIEW: BuildPreview = {
  speed: 1,
  capacity: 10,
  build_cost: 570000,
  maintenance_per_tick: 25,
  fuel_per_leg: 200,
  blocker: null,
};

// The backend's verdict when credits do not cover the cost (SHB-017).
const UNAFFORDABLE: BuildPreview = {
  ...PREVIEW,
  blocker: { kind: "insufficient-credits", required: 570000, available: 100 },
};

beforeEach(() => vi.clearAllMocks());

// ── buildBlockReason (pure) ───────────────────────────────────────────────

describe("buildBlockReason", () => {
  it("asks for both blocks when a selection is missing", () => {
    expect(buildBlockReason(null, null, null)).toBe("shipyard.builder.choose-blocks");
    expect(buildBlockReason("e", null, null)).toBe("shipyard.builder.choose-blocks");
  });

  it("returns null while the preview is still loading", () => {
    expect(buildBlockReason("e", "p", null)).toBeNull();
  });

  it("DEBT-018: shows the backend's insufficient-credits blocker as unaffordable", () => {
    expect(buildBlockReason("e", "p", UNAFFORDABLE)).toBe("shipyard.builder.unaffordable");
  });

  it("DEBT-018: allows the build when the backend reports no blocker", () => {
    expect(buildBlockReason("e", "p", PREVIEW)).toBeNull();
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
    expect(result.current.failure).toBeNull();
  });

  it("DEBT-018: blocks the build on the backend's verdict, whatever the credits it was handed", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(UNAFFORDABLE);

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.preview).toEqual(UNAFFORDABLE));
    expect(result.current.canBuild).toBe(false);
    expect(result.current.reason).toBe("shipyard.builder.unaffordable");
  });

  it("DEBT-018: does not block on its own arithmetic when the backend reports no blocker", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);

    const { result } = renderHook(() => useShipyard(100));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.preview).toEqual(PREVIEW));
    expect(result.current.canBuild).toBe(true);
    expect(result.current.reason).toBeNull();
  });

  it("DEBT-018: does not allow building before the backend has answered", async () => {
    let answer: (preview: BuildPreview) => void = () => {};
    vi.mocked(gateway.previewBuild).mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });

    expect(result.current.reason).toBeNull();
    expect(result.current.canBuild).toBe(false);

    await act(async () => answer(PREVIEW));
    expect(result.current.canBuild).toBe(true);
  });

  it("DEBT-018: does not allow building when the preview could not be fetched", async () => {
    vi.mocked(gateway.previewBuild).mockRejectedValue(
      new CommandRefused({ code: "EngineNotFound", engine_id: "warp" }),
    );

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("warp");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.failure).toEqual({ key: "error.engine-not-found" }));
    expect(result.current.canBuild).toBe(false);
  });

  it("DEBT-018: asks the backend again when the credits change", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValueOnce(UNAFFORDABLE).mockResolvedValue(PREVIEW);

    const { result, rerender } = renderHook(({ credits }) => useShipyard(credits), {
      initialProps: { credits: 100 },
    });
    act(() => {
      result.current.selectEngine("chemical-mk1");
      result.current.selectPayload("passenger-1");
    });
    await waitFor(() => expect(result.current.reason).toBe("shipyard.builder.unaffordable"));

    rerender({ credits: 600_000 });

    await waitFor(() => expect(result.current.canBuild).toBe(true));
    expect(gateway.previewBuild).toHaveBeenCalledTimes(2);
  });

  it("surfaces an error message when the preview fetch rejects", async () => {
    vi.mocked(gateway.previewBuild).mockRejectedValue(
      new CommandRefused({ code: "EngineNotFound", engine_id: "warp" }),
    );

    const { result } = renderHook(() => useShipyard(1_000_000));
    act(() => {
      result.current.selectEngine("warp");
      result.current.selectPayload("passenger-1");
    });

    await waitFor(() => expect(result.current.failure).toEqual({ key: "error.engine-not-found" }));
    expect(result.current.preview).toBeNull();
  });

  it("captures the error message when build rejects", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockRejectedValue(
      new CommandRefused({ code: "InsufficientCredits", required: 570000, available: 0 }),
    );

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
    expect(result.current.failure).toEqual({
      key: "error.insufficient-credits",
      params: { required: "$570,000", available: "$0" },
    });
  });
});
