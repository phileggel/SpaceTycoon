import type { Body, Route, ShipView, WorldSnapshot } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { Application, extend, useApplication, useTick } from "@pixi/react";
import { Container, Graphics, Text } from "pixi.js";
import { useEffect, useMemo, useRef } from "react";
import { type Point, bodyLayout, shipPoint } from "./layout";

// Register the Pixi classes used as JSX elements (`<pixiContainer>`, …).
extend({ Container, Graphics, Text });

const DEEP = 0x0a1628;
const ACCENT = 0xff8c42;
const ROUTE = 0x1e3a5f;
const LABEL = "#cbd5e1";

/** Per-frame easing toward the target — render smoothing for the discrete tick. */
const EASE = 0.12;

/**
 * The space map (ENG-025): bodies, routes, and ships drawn on a PixiJS canvas.
 * Bodies + routes are static per world update; each ship eases toward its
 * derived position every frame, so motion stays smooth between the 1–4 Hz ticks.
 */
export function SpaceCanvas({ world }: { world: WorldSnapshot }) {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    logger.info("space_view canvas mounted");
  }, []);
  return (
    <div
      ref={host}
      data-testid="space-canvas"
      role="img"
      aria-label={t("space_view.canvas.label")}
      className="h-[420px] w-full overflow-hidden border border-white/10 bg-deep"
    >
      <Application resizeTo={host} background={DEEP} antialias>
        <Scene world={world} />
      </Application>
    </div>
  );
}

function Scene({ world }: { world: WorldSnapshot }) {
  const { app, isInitialised } = useApplication();
  // Recompute the body layout only when the world changes, not on every
  // resize-triggered re-render. Kept above the early return (Rules of Hooks).
  const layout = useMemo(() => bodyLayout(world), [world]);
  if (!isInitialised) return null;

  const { width, height } = app.screen;

  return (
    <pixiContainer>
      {world.routes.map((route) => (
        <RouteLine key={route.id} route={route} layout={layout} width={width} height={height} />
      ))}
      {world.bodies.map((body) => {
        const pos = layout.get(body.id);
        return pos ? (
          <BodyNode key={body.id} body={body} pos={pos} width={width} height={height} />
        ) : null;
      })}
      {world.ships.map((ship) => (
        <ShipMarker key={ship.id} ship={ship} layout={layout} width={width} height={height} />
      ))}
    </pixiContainer>
  );
}

function RouteLine({
  route,
  layout,
  width,
  height,
}: {
  route: Route;
  layout: Map<string, Point>;
  width: number;
  height: number;
}) {
  const from = layout.get(route.from_body_id);
  const to = layout.get(route.to_body_id);
  if (!from || !to) return null;
  return (
    <pixiGraphics
      draw={(g) => {
        g.clear();
        g.moveTo(from.x * width, from.y * height)
          .lineTo(to.x * width, to.y * height)
          .stroke({ width: 2, color: ROUTE });
      }}
    />
  );
}

function BodyNode({
  body,
  pos,
  width,
  height,
}: {
  body: Body;
  pos: Point;
  width: number;
  height: number;
}) {
  const cx = pos.x * width;
  const cy = pos.y * height;
  return (
    <pixiContainer>
      <pixiGraphics
        draw={(g) => {
          g.clear();
          g.circle(cx, cy, 18).fill({ color: DEEP });
          g.circle(cx, cy, 18).stroke({ width: 3, color: ACCENT });
        }}
      />
      <pixiText
        text={body.name}
        x={cx}
        y={cy + 32}
        anchor={0.5}
        style={{ fill: LABEL, fontSize: 13, fontFamily: "system-ui" }}
      />
    </pixiContainer>
  );
}

function ShipMarker({
  ship,
  layout,
  width,
  height,
}: {
  ship: ShipView;
  layout: Map<string, Point>;
  width: number;
  height: number;
}) {
  const ref = useRef<Container>(null);
  const shown = useRef<Point | null>(null);
  const target = useRef<Point | null>(null);

  // Stash the latest target in a ref (read by useTick after commit) rather than
  // state, so a new world doesn't trigger a per-frame React re-render. The ref
  // write in render is the intentional escape hatch for imperative animation.
  const norm = shipPoint(ship.state, layout);
  target.current = norm ? { x: norm.x * width, y: norm.y * height } : null;

  useTick(() => {
    const node = ref.current;
    const to = target.current;
    if (!node || !to) return;
    if (!shown.current) shown.current = { ...to };
    shown.current.x += (to.x - shown.current.x) * EASE;
    shown.current.y += (to.y - shown.current.y) * EASE;
    node.x = shown.current.x;
    node.y = shown.current.y;
  });

  return (
    <pixiContainer ref={ref}>
      <pixiGraphics
        draw={(g) => {
          g.clear();
          g.circle(0, 0, 7).fill({ color: ACCENT });
          g.circle(0, 0, 7).stroke({ width: 2, color: 0xffffff });
        }}
      />
    </pixiContainer>
  );
}
