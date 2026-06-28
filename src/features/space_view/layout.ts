import type { ShipState, WorldSnapshot } from "@/infra/gateway/world";

/** A point in normalised canvas space — both axes in `[0, 1]`. */
export interface Point {
  x: number;
  y: number;
}

/**
 * Normalised positions for every body, evenly spaced on a centre band. Bodies
 * carry no coordinates in the snapshot, so the view lays them out
 * deterministically from their order (stable across ticks → no jitter).
 */
export function bodyLayout(world: WorldSnapshot): Map<string, Point> {
  const layout = new Map<string, Point>();
  const count = world.bodies.length;
  world.bodies.forEach((body, index) => {
    const x = count <= 1 ? 0.5 : 0.15 + (0.7 * index) / (count - 1);
    layout.set(body.id, { x, y: 0.5 });
  });
  return layout;
}

/** Linear interpolation between two points. */
export function lerp(from: Point, to: Point, t: number): Point {
  return { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t };
}

/**
 * A ship's normalised position from its state: at a body when idle/loading, and
 * a fraction along its leg when in transit (the fraction is the per-leg
 * progress; the canvas smooths the steps between ticks — ENG-025). Returns
 * `null` when a referenced body is unknown.
 */
export function shipPoint(state: ShipState, layout: Map<string, Point>): Point | null {
  switch (state.kind) {
    case "IdleAtBody":
    case "Loading":
      return layout.get(state.body_id) ?? null;
    case "InTransit": {
      const from = layout.get(state.from_body_id);
      const to = layout.get(state.to_body_id);
      if (!from || !to) return null;
      const progress = state.duration_ticks > 0 ? state.progress_ticks / state.duration_ticks : 0;
      return lerp(from, to, progress);
    }
  }
}
