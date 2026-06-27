import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type TickSpeed, tickIntervalMs, useTicker } from "./useTicker";

afterEach(() => {
  vi.useRealTimers();
});

describe("tickIntervalMs", () => {
  it("maps each speed to its real-time cadence (pause = null)", () => {
    expect(tickIntervalMs("pause")).toBeNull();
    expect(tickIntervalMs("slow")).toBe(2000);
    expect(tickIntervalMs("medium")).toBe(1000);
    expect(tickIntervalMs("fast")).toBe(400);
  });
});

describe("useTicker", () => {
  it("starts paused and never ticks until a speed is chosen", async () => {
    vi.useFakeTimers();
    const tick = vi.fn().mockResolvedValue(undefined);

    const { result } = renderHook(() => useTicker(tick));
    expect(result.current.speed).toBe<TickSpeed>("pause");

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(tick).not.toHaveBeenCalled();
  });

  it("advances one tick per interval while running", async () => {
    vi.useFakeTimers();
    const tick = vi.fn().mockResolvedValue(undefined);

    const { result } = renderHook(() => useTicker(tick));
    act(() => result.current.setSpeed("fast"));

    await act(async () => {
      await vi.advanceTimersByTimeAsync(400);
    });
    expect(tick).toHaveBeenCalledTimes(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(400);
    });
    expect(tick).toHaveBeenCalledTimes(2);
  });

  it("stops ticking when switched back to pause", async () => {
    vi.useFakeTimers();
    const tick = vi.fn().mockResolvedValue(undefined);

    const { result } = renderHook(() => useTicker(tick));
    act(() => result.current.setSpeed("fast"));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(400);
    });
    expect(tick).toHaveBeenCalledTimes(1);

    act(() => result.current.setSpeed("pause"));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(tick).toHaveBeenCalledTimes(1);
  });

  it("does not overlap ticks — waits for each to resolve before rescheduling", async () => {
    vi.useFakeTimers();
    let resolveTick: () => void = () => {};
    const tick = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          resolveTick = resolve;
        }),
    );

    const { result } = renderHook(() => useTicker(tick));
    act(() => result.current.setSpeed("fast"));

    // First tick fires and stays in flight; further time does not queue more.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000);
    });
    expect(tick).toHaveBeenCalledTimes(1);

    // Once it resolves, the next interval schedules the following tick.
    await act(async () => {
      resolveTick();
      await vi.advanceTimersByTimeAsync(400);
    });
    expect(tick).toHaveBeenCalledTimes(2);
  });
});
