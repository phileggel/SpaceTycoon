import type { Body } from "@/infra/gateway/world";
import { describe, expect, it } from "vitest";
import { type Point, bodyLayout, viewport } from "./layout";

const CANVAS = { width: 1000, height: 400 };

function body(id: string, position: [number, number]): Body {
  return { id, name: id, position };
}

function expectPoint(point: Point | undefined, x: number, y: number) {
  expect(point?.x).toBeCloseTo(x);
  expect(point?.y).toBeCloseTo(y);
}

describe("viewport", () => {
  it("LIN-062: frames the bodies' own positions between the margins", () => {
    const toView = viewport([body("earth", [0, 0]), body("station", [40, 0])], CANVAS);
    expectPoint(toView([0, 0]), 150, 200);
    expectPoint(toView([40, 0]), 850, 200);
  });

  it("LIN-062: maps any world position, such as a ship's, with the same transform", () => {
    const toView = viewport([body("earth", [0, 0]), body("station", [40, 0])], CANVAS);
    expectPoint(toView([10, 0]), 325, 200);
  });

  it("centres a single body", () => {
    const toView = viewport([body("earth", [42, -7])], CANVAS);
    expectPoint(toView([42, -7]), 500, 200);
  });

  it("centres everything when there is no body to frame", () => {
    const toView = viewport([], CANVAS);
    expectPoint(toView([3, 4]), 500, 200);
  });

  it("scales both axes by one factor, so distances keep their proportions", () => {
    // 100 × 50 world units into 700 × 280 free pixels: the height decides (5.6 px per unit).
    const toView = viewport([body("a", [0, 0]), body("b", [100, 50])], CANVAS);
    expectPoint(toView([0, 0]), 220, 60);
    expectPoint(toView([100, 50]), 780, 340);
  });

  it("does not depend on the order of the bodies", () => {
    const toView = viewport([body("station", [40, 0]), body("earth", [0, 0])], CANVAS);
    expectPoint(toView([0, 0]), 150, 200);
  });
});

describe("bodyLayout", () => {
  it("places every body by id", () => {
    const bodies = [body("earth", [0, 0]), body("station", [40, 0])];
    const layout = bodyLayout(bodies, viewport(bodies, CANVAS));
    expectPoint(layout.get("earth"), 150, 200);
    expectPoint(layout.get("station"), 850, 200);
    expect(layout.get("mars")).toBeUndefined();
  });
});
