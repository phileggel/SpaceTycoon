import { describe, expect, it } from "vitest";
import { type Glide, advanceGlide, glidePosition, startGlide } from "./glide";

type Place = [number, number];

/** Runs `frames` frames, `deltaMs` apart, with the ship reported at `goal` and ticks `periodMs` apart. */
function run(
  glide: Glide,
  goal: Place,
  periodMs: number | null,
  deltaMs: number,
  frames = 1,
): Glide {
  let next = glide;
  for (let frame = 0; frame < frames; frame += 1) {
    next = advanceGlide(next, { goal, periodMs, deltaMs });
  }
  return next;
}

function expectAt(glide: Glide, x: number, y: number) {
  const [gx, gy] = glidePosition(glide);
  expect(gx).toBeCloseTo(x);
  expect(gy).toBeCloseTo(y);
}

describe("glide", () => {
  it("ENG-029: a marker that appears starts in place", () => {
    expectAt(startGlide([3, 4]), 3, 4);
    expectAt(run(startGlide([3, 4]), [3, 4], 250, 16, 10), 3, 4);
  });

  it("ENG-026: moves in a straight line, in step with the time elapsed", () => {
    // The ship is reported 8 units right and 4 up; ticks are 400 ms apart.
    const departing = run(startGlide([0, 0]), [8, 4], 400, 0);
    expectAt(departing, 0, 0);
    const quarter = run(departing, [8, 4], 400, 100);
    expectAt(quarter, 2, 1);
    expectAt(run(quarter, [8, 4], 400, 100), 4, 2);
  });

  it("ENG-026: comes to rest at the reported place after one step", () => {
    const departing = run(startGlide([0, 0]), [8, 4], 400, 0);
    const arrived = run(departing, [8, 4], 400, 100, 4);
    expectAt(arrived, 8, 4);
    expectAt(run(arrived, [8, 4], 400, 100, 5), 8, 4);
    // A frame longer than the step, as after a stalled tab, does not overshoot.
    expectAt(run(departing, [8, 4], 400, 60_000), 8, 4);
  });

  it("ENG-026: equal steps one tick period apart chain into one constant speed", () => {
    // A tick every 400 ms moves the ship 2 units; frames are 100 ms apart.
    let glide = startGlide([0, 0]);
    const seen: number[] = [];
    for (const goalX of [2, 4, 6]) {
      for (let frame = 0; frame < 4; frame += 1) {
        glide = run(glide, [goalX, 0], 400, 100);
        seen.push(glidePosition(glide)[0]);
      }
    }
    // Half a unit more on every frame, across the three ticks.
    seen.forEach((x, index) => expect(x).toBeCloseTo(0.5 * index));
  });

  it("ENG-026: a new place mid-way starts from where the marker is", () => {
    const departing = run(startGlide([0, 0]), [8, 0], 400, 0);
    const midway = run(departing, [8, 0], 400, 200);
    expectAt(midway, 4, 0);
    const redirected = run(midway, [4, 8], 400, 0);
    expectAt(redirected, 4, 0);
    expectAt(run(redirected, [4, 8], 400, 100), 4, 2);
  });

  it("ENG-027: a step lasts the tick period reported when it starts", () => {
    const slow = run(run(startGlide([0, 0]), [10, 0], 1000, 0), [10, 0], 1000, 250);
    expectAt(slow, 2.5, 0);
    const fast = run(run(startGlide([0, 0]), [10, 0], 250, 0), [10, 0], 250, 125);
    expectAt(fast, 5, 0);
  });

  it("ENG-027: a tick period of zero puts the marker at the reported place at once", () => {
    const moved = run(startGlide([0, 0]), [10, 0], 0, 0);
    expectAt(run(moved, [10, 0], 0, 16), 10, 0);
  });

  it("ENG-027: a change of speed does not move a marker already on its way", () => {
    const departing = run(startGlide([0, 0]), [8, 0], 400, 0);
    const midway = run(departing, [8, 0], 400, 200);
    // The speed changes, then the world pauses: the step keeps its 400 ms.
    expectAt(run(midway, [8, 0], 200, 100), 6, 0);
    expectAt(run(midway, [8, 0], null, 100), 6, 0);
  });

  it("ENG-028: with no tick period ever reported, the marker waits, then makes its step", () => {
    // The first world after un-pausing can arrive before the speed answer.
    const waiting = run(startGlide([0, 0]), [10, 0], null, 100, 3);
    expectAt(waiting, 0, 0);
    // The step starts on the frame the period arrives, however long that frame was.
    const started = run(waiting, [10, 0], 250, 125);
    expectAt(started, 0, 0);
    expectAt(run(started, [10, 0], 250, 125), 5, 0);
  });

  it("ENG-028: once a tick period was reported, a step made at pause uses the latest one", () => {
    const parked = run(startGlide([0, 0]), [0, 0], 250, 16);
    const moved = run(parked, [10, 0], null, 0);
    expectAt(run(moved, [10, 0], null, 125), 5, 0);
  });
});
