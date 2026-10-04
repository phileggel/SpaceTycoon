import type { Body } from "@/infra/gateway/world";

/** A point on the canvas, in pixels. */
export interface Point {
  x: number;
  y: number;
}

/** The canvas the camera frames the world into, in pixels. */
export interface CanvasSize {
  width: number;
  height: number;
}

/** A transform from a position in world units, as the backend sends it, to the canvas. */
export type Camera = (position: Body["position"]) => Point;

/** Share of the canvas kept free on each side of the outermost bodies. */
const MARGIN = 0.15;

/** The middle and the length of the range `values` covers. */
function extent(values: number[]): { mid: number; span: number } {
  const min = Math.min(...values);
  const max = Math.max(...values);
  return { mid: (min + max) / 2, span: max - min };
}

/**
 * The camera: it centres the bodies on the canvas and scales both axes by the
 * same factor, the largest that keeps every body inside the margins, so
 * distances keep their proportions. Where bodies and ships are is the
 * backend's (their `position`); this only frames them. A ship is always on a
 * body or between two (LIN-025), so framing the bodies frames the ships.
 */
export function viewport(bodies: Body[], canvas: CanvasSize): Camera {
  const centre = { x: canvas.width / 2, y: canvas.height / 2 };
  if (bodies.length === 0) return () => centre;
  const positions = bodies.map((body) => body.position);
  const x = extent(positions.map(([px]) => px));
  const y = extent(positions.map(([, py]) => py));
  const room = 1 - 2 * MARGIN;
  // A flat axis divides by zero and sets no limit; when both are flat (one
  // body, or all in one place) there is nothing to scale.
  const scale = Math.min((canvas.width * room) / x.span, (canvas.height * room) / y.span);
  if (!Number.isFinite(scale)) return () => centre;
  return ([px, py]) => ({
    x: centre.x + (px - x.mid) * scale,
    y: centre.y + (py - y.mid) * scale,
  });
}

/** Every body's point on the canvas, by id — for drawing routes. */
export function bodyLayout(bodies: Body[], toView: Camera): Map<string, Point> {
  return new Map(bodies.map((body) => [body.id, toView(body.position)]));
}
