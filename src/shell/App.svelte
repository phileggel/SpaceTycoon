<script lang="ts">
import {
  type Route,
  type Ship,
  type WorldSnapshot,
  advanceTick,
  assignShipToRoute,
  getWorldSnapshot,
} from "@/features/simulation/gateway";
import { logger } from "@/infra/logger";
import { onMount } from "svelte";

const TIERS = ["ferry", "lunar", "planetar", "system", "intergalactic"] as const;
type Tier = (typeof TIERS)[number];

function tierRank(tier: string): number {
  return TIERS.indexOf(tier as Tier);
}

let world: WorldSnapshot | null = $state(null);
let errorMessage: string | null = $state(null);
let isBusy = $state(false);

onMount(() => {
  logger.info("app mounted");
  void refreshWorld();
});

async function refreshWorld() {
  await runWorldCommand(() => getWorldSnapshot());
}

async function assignRoute(routeId: string) {
  await runWorldCommand(() => assignShipToRoute("ship1", routeId));
}

async function tick() {
  await runWorldCommand(() => advanceTick());
}

async function runWorldCommand(command: () => Promise<WorldSnapshot>) {
  isBusy = true;
  errorMessage = null;

  try {
    world = await command();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "World command failed";
    logger.error("world command failed", { error });
  } finally {
    isBusy = false;
  }
}

function bodyName(bodyId: string): string {
  return world?.bodies.find((body) => body.id === bodyId)?.name ?? bodyId;
}

function routeDisplayName(routeId: string): string {
  return world?.routes.find((route) => route.id === routeId)?.name ?? routeId;
}

function shipStatus(ship: Ship): string {
  switch (ship.state.kind) {
    case "IdleAtBody":
      return `Idle at ${bodyName(ship.state.body_id)}`;
    case "Loading":
      return `Loading at ${bodyName(ship.state.body_id)} — preparing ${routeDisplayName(ship.state.route_id)}`;
    case "InTransit":
      return `In transit ${bodyName(ship.state.from_body_id)} → ${bodyName(ship.state.to_body_id)}`;
  }
}

function canAssign(ship: Ship, route: Route): boolean {
  if (ship.state.kind !== "IdleAtBody") return false;
  if (ship.state.body_id !== route.from_body_id) return false;
  return tierRank(ship.class) >= tierRank(route.min_tier);
}

function disableReason(ship: Ship, route: Route): string {
  if (ship.state.kind === "Loading") return "Ship is loading";
  if (ship.state.kind === "InTransit") return "Ship is in transit";
  if (ship.state.body_id !== route.from_body_id) {
    return `Ship is at ${bodyName(ship.state.body_id)}`;
  }
  if (tierRank(ship.class) < tierRank(route.min_tier)) {
    return `Requires ${route.min_tier} class`;
  }
  return "";
}
</script>

<main class="min-h-screen bg-deep text-slate-100">
  <section class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8">
    <header class="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-5">
      <div>
        <p class="text-sm font-semibold uppercase tracking-wide text-accent">
          Manual tick world
        </p>
        <h1 class="mt-1 text-3xl font-bold">SpaceTycoon</h1>
      </div>
      <div class="rounded border border-accent/40 px-4 py-2 text-right">
        <p class="text-xs uppercase text-slate-400">Tick</p>
        <p class="text-2xl font-bold text-accent">{world?.tick ?? "-"}</p>
      </div>
    </header>

    {#if errorMessage}
      <p class="border border-red-400/60 bg-red-950/40 px-4 py-3 text-sm text-red-100">
        {errorMessage}
      </p>
    {/if}

    {#if world}
      <div class="grid gap-4 md:grid-cols-3">
        {#each world.bodies as body}
          <section class="border border-white/10 bg-white/[0.03] p-4">
            <p class="text-xs uppercase text-slate-400">Body</p>
            <h2 class="mt-1 text-xl font-semibold">{body.name}</h2>
            <p class="mt-3 font-mono text-sm text-slate-400">{body.id}</p>
          </section>
        {/each}
      </div>

      <section class="border border-white/10 bg-white/[0.03] p-5">
        <div class="flex flex-wrap items-start justify-between gap-4">
          <div>
            <p class="text-xs uppercase text-slate-400">Ship</p>
            <h2 class="mt-1 text-2xl font-semibold">
              {world.ships[0]?.name}
              {#if world.ships[0]}
                <span
                  class="ml-2 border border-accent/40 px-2 py-0.5 text-xs font-mono uppercase text-accent"
                >
                  {world.ships[0].class}
                </span>
              {/if}
            </h2>
            {#if world.ships[0]}
              <p class="mt-2 text-slate-300">{shipStatus(world.ships[0])}</p>
            {/if}
          </div>

          <button
            id="simulation-advance-tick"
            class="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:opacity-50"
            disabled={isBusy}
            onclick={tick}
            type="button"
          >
            Advance Tick
          </button>
        </div>

        {#if world.ships[0]?.state.kind === "InTransit"}
          <div class="mt-6">
            <div class="mb-2 flex justify-between text-sm text-slate-300">
              <span>Progress</span>
              <span>
                {world.ships[0].state.progress_ticks} / {world.ships[0].state.duration_ticks}
              </span>
            </div>
            <div class="h-3 border border-white/10 bg-black/30">
              <div
                class="h-full bg-accent"
                style={`width: ${(world.ships[0].state.progress_ticks / world.ships[0].state.duration_ticks) * 100}%`}
              ></div>
            </div>
          </div>
        {/if}
      </section>

      <section class="border border-white/10 bg-white/[0.03] p-5">
        <p class="text-xs uppercase text-slate-400">Routes</p>
        <ul class="mt-3 grid gap-3 md:grid-cols-2">
          {#each world.routes as route}
            {@const ship = world.ships[0]}
            {@const eligible = ship ? canAssign(ship, route) : false}
            {@const reason = ship && !eligible ? disableReason(ship, route) : ""}
            <li class="flex flex-wrap items-center justify-between gap-3 border border-white/10 p-3">
              <div>
                <p class="font-semibold">{route.name}</p>
                <p class="mt-1 font-mono text-xs text-slate-400">
                  {route.duration_ticks} ticks · min tier
                  <span class="text-accent">{route.min_tier}</span>
                </p>
                {#if reason}
                  <p class="mt-1 text-xs text-slate-500">{reason}</p>
                {/if}
              </div>
              <button
                id="simulation-assign-{route.id}"
                class="border border-accent bg-accent px-3 py-1.5 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-500"
                disabled={isBusy || !eligible}
                onclick={() => assignRoute(route.id)}
                type="button"
              >
                Assign
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <p class="text-slate-300">Loading world...</p>
    {/if}
  </section>
</main>
