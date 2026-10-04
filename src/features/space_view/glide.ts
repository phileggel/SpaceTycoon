import type { Body } from "@/infra/gateway/world";

/** A place in world units, as the backend reports it: `[x, y]`. */
type Place = Body["position"];

/**
 * A ship marker on its way from one reported place to the next (ENG-026).
 * Presentation only: nothing here is sent back to the backend.
 */
export interface Glide {
  from: Place;
  to: Place;
  /** Time spent on the current step. */
  elapsedMs: number;
  /** How long the step lasts (ENG-027); `null` while it waits for a tick period (ENG-028). */
  durationMs: number | null;
  /** The latest tick period the backend reported, if any. */
  periodMs: number | null;
}

/**
 * One rendered frame: the latest reported place, the tick period the backend
 * reports (`null` when the world is paused or has not answered), and the time
 * since the last frame.
 */
export interface Frame {
  goal: Place;
  periodMs: number | null;
  deltaMs: number;
}

function along(from: Place, to: Place, share: number): Place {
  const [fx, fy] = from;
  const [tx, ty] = to;
  return [fx + (tx - fx) * share, fy + (ty - fy) * share];
}

/** A marker that appears: in place, with no step to make (ENG-029). */
export function startGlide(at: Place): Glide {
  return { from: at, to: at, elapsedMs: 0, durationMs: null, periodMs: null };
}

/**
 * The glide one frame later. The marker moves along its step in proportion to
 * the time elapsed; a new reported place opens a step from where the marker
 * is, lasting one tick period, so equal steps chain into one constant speed.
 */
export function advanceGlide(glide: Glide, { goal, periodMs: reportedMs, deltaMs }: Frame): Glide {
  const periodMs = reportedMs ?? glide.periodMs;
  const durationMs = glide.durationMs ?? periodMs;
  // A step that was waiting for its tick period starts on this frame (ENG-028).
  const elapsedMs =
    glide.durationMs === null ? 0 : Math.min(glide.elapsedMs + deltaMs, glide.durationMs);
  const now = { ...glide, elapsedMs, durationMs, periodMs };
  const [gx, gy] = goal;
  const [tx, ty] = glide.to;
  if (gx === tx && gy === ty) return now;
  return { from: glidePosition(now), to: goal, elapsedMs: 0, durationMs: periodMs, periodMs };
}

/** Where the marker is now, in world units. */
export function glidePosition({ from, to, elapsedMs, durationMs }: Glide): Place {
  if (durationMs === null) return from;
  return along(from, to, durationMs === 0 ? 1 : elapsedMs / durationMs);
}
