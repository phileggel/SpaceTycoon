import type { Body, FleetShip, Route, WorldSnapshot } from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { palette } from "@/ui/theme";
import { Application, extend, useApplication, useTick } from "@pixi/react";
import {
  Circle,
  Container,
  type FederatedPointerEvent,
  Graphics,
  Text,
  type Ticker,
} from "pixi.js";
import { useCallback, useEffect, useLayoutEffect, useReducer, useRef, useState } from "react";
import { type Glide, advanceGlide, glidePosition, startGlide } from "./glide";
import { type Camera, type Point, bodyLayout, viewport } from "./layout";

// Register the Pixi classes used as JSX elements (`<pixiContainer>`, …).
extend({ Container, Graphics, Text });

// Bodies and their names carry no role, so no colour of the palette.
const NEUTRAL = "#cbd5e1";
const ROUTE = 0x1e3a5f;
const STATE_COLOUR: Record<FleetShip["activity"]["kind"], string> = {
  idle: palette.idle,
  loading: palette.loading,
  "in-transit": palette.transit,
};

/** Where a click reaches a ship: wider than its marker, narrower than a body. */
const SHIP_REACH = new Circle(0, 0, 12);

/** The body or the ship the player chose (LIN-072). */
export interface Chosen {
  kind: "body" | "ship";
  id: string;
}

interface SceneProps {
  world: WorldSnapshot;
  /** The time between two ticks the backend reports; `null` when paused or not yet known. */
  tickPeriodMs: number | null;
  chosen: Chosen | null;
  onChoose: (chosen: Chosen | null) => void;
}

/**
 * The space map (ENG-025): bodies, routes, and ships drawn on a PixiJS canvas.
 * Bodies + routes are static per world update; each ship glides from one
 * reported place to the next over one tick period (ENG-026), so the discrete
 * ticks do not show. A click on a body or a ship chooses it, a click elsewhere
 * chooses nothing (LIN-072). The map is for the pointer alone: the names in the
 * side panel are its equivalent for the keyboard and assistive technology (LIN-074).
 */
export function SpaceCanvas({ world, tickPeriodMs, chosen, onChoose }: SceneProps) {
  const host = useRef<HTMLDivElement>(null);
  // Pixi starts with the scene of the first render: what changed while it was
  // starting is only drawn by another one.
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  useEffect(() => {
    logger.info("space_view canvas mounted");
  }, []);
  return (
    <div
      ref={host}
      data-testid="space-canvas"
      role="img"
      aria-label={t("space_view.canvas.label")}
      className="h-full w-full overflow-hidden bg-deep"
    >
      <Application onInit={redraw} resizeTo={host} background={palette.deep} antialias>
        <Scene world={world} tickPeriodMs={tickPeriodMs} chosen={chosen} onChoose={onChoose} />
      </Application>
    </div>
  );
}

function Scene({ world, tickPeriodMs, chosen, onChoose }: SceneProps) {
  const { app, isInitialised } = useApplication();
  // The latest tick period reported, kept through a pause for every marker,
  // including one that appears meanwhile (ENG-028).
  const [knownPeriodMs, setKnownPeriodMs] = useState(tickPeriodMs);
  if (tickPeriodMs !== null && tickPeriodMs !== knownPeriodMs) setKnownPeriodMs(tickPeriodMs);
  // Pixi resizes the canvas by itself; only a render re-frames what is on it.
  const [, reframe] = useReducer((count: number) => count + 1, 0);
  useEffect(() => {
    if (!isInitialised) return;
    const { renderer } = app;
    renderer.on("resize", reframe);
    return () => {
      renderer.off("resize", reframe);
    };
  }, [app, isInitialised]);
  if (!isInitialised) return null;

  // The camera frames the bodies in the canvas as it is now (LIN-062).
  const toView = viewport(world.bodies, app.screen);
  const layout = bodyLayout(world.bodies, toView);
  // On the press, not the release: by then a ship under way has left the pointer.
  const onPress = (next: Chosen | null) => (event: FederatedPointerEvent) => {
    // Pixi also runs the map's handler for a press on what the map contains.
    if (event.target === event.currentTarget && event.button === 0) onChoose(next);
  };
  const isChosen = (kind: Chosen["kind"], id: string) => chosen?.kind === kind && chosen.id === id;

  return (
    <pixiContainer eventMode="static" hitArea={app.screen} onPointerDown={onPress(null)}>
      {world.routes.map((route) => (
        <RouteLine key={route.id} route={route} layout={layout} />
      ))}
      {world.bodies.map((body) => {
        const pos = layout.get(body.id);
        return pos ? (
          <BodyNode
            key={body.id}
            body={body}
            pos={pos}
            chosen={isChosen("body", body.id)}
            onPress={onPress({ kind: "body", id: body.id })}
          />
        ) : null;
      })}
      {world.ships.map((ship) => (
        <ShipMarker
          key={ship.id}
          place={ship.position}
          colour={STATE_COLOUR[ship.activity.kind]}
          periodMs={tickPeriodMs ?? knownPeriodMs}
          toView={toView}
          chosen={isChosen("ship", ship.id)}
          onPress={onPress({ kind: "ship", id: ship.id })}
        />
      ))}
    </pixiContainer>
  );
}

function RouteLine({ route, layout }: { route: Route; layout: Map<string, Point> }) {
  const from = layout.get(route.from_body_id);
  const to = layout.get(route.to_body_id);
  if (!from || !to) return null;
  return (
    <pixiGraphics
      draw={(g) => {
        g.clear();
        g.moveTo(from.x, from.y).lineTo(to.x, to.y).stroke({ width: 2, color: ROUTE });
      }}
    />
  );
}

function BodyNode({
  body,
  pos,
  chosen,
  onPress,
}: {
  body: Body;
  pos: Point;
  chosen: boolean;
  onPress: (event: FederatedPointerEvent) => void;
}) {
  const cx = pos.x;
  const cy = pos.y;
  return (
    <pixiContainer eventMode="static" cursor="pointer" onPointerDown={onPress}>
      <pixiGraphics
        draw={(g) => {
          g.clear();
          g.circle(cx, cy, 18).fill({ color: palette.deep });
          g.circle(cx, cy, 18).stroke({ width: 3, color: NEUTRAL });
        }}
      />
      <pixiText
        text={body.name}
        x={cx}
        y={cy + 32}
        anchor={0.5}
        style={{ fill: NEUTRAL, fontSize: 13, fontFamily: "system-ui" }}
      />
      {chosen && (
        // Out of the pointer's reach: a chosen body is no wider to click.
        <pixiGraphics
          eventMode="none"
          draw={(g) => {
            g.clear();
            g.circle(cx, cy, 25).stroke({ width: 3, color: palette.accent });
          }}
        />
      )}
    </pixiContainer>
  );
}

/** A ship's marker, gliding from one reported place to the next (ENG-026). */
function ShipMarker({
  place,
  colour,
  periodMs,
  toView,
  chosen,
  onPress,
}: {
  place: Body["position"];
  colour: string;
  periodMs: number | null;
  toView: Camera;
  chosen: boolean;
  onPress: (event: FederatedPointerEvent) => void;
}) {
  const ref = useRef<Container>(null);
  const glide = useRef<Glide | null>(null);

  // The frame callback reads the latest world from a ref rather than state, so
  // a new world doesn't trigger a per-frame React re-render.
  const latest = useRef({ place, periodMs, toView });
  useLayoutEffect(() => {
    latest.current = { place, periodMs, toView };
  });

  // `elapsedMS` is the real time since the last frame: Pixi caps `deltaMS`, so
  // a stalled tab would otherwise leave the marker behind.
  const onFrame = useCallback((ticker: Ticker) => {
    const node = ref.current;
    if (!node) return;
    const world = latest.current;
    glide.current = advanceGlide(glide.current ?? startGlide(world.place), {
      goal: world.place,
      periodMs: world.periodMs,
      deltaMs: ticker.elapsedMS,
    });
    const at = world.toView(glidePosition(glide.current));
    node.x = at.x;
    node.y = at.y;
  }, []);
  useTick(onFrame);

  return (
    <pixiContainer
      ref={ref}
      eventMode="static"
      cursor="pointer"
      hitArea={SHIP_REACH}
      onPointerDown={onPress}
    >
      <pixiGraphics
        draw={(g) => {
          g.clear();
          g.circle(0, 0, 7).fill({ color: colour });
          g.circle(0, 0, 7).stroke({ width: 2, color: 0xffffff });
          if (chosen) g.circle(0, 0, 14).stroke({ width: 3, color: palette.accent });
        }}
      />
    </pixiContainer>
  );
}
