<script lang="ts">
import {
  type Ship,
  type WorldSnapshot,
  advanceTick,
  assignShipToRoute,
  getWorldSnapshot,
} from "@/features/simulation/gateway";
import { logger } from "@/infra/logger";
import { onMount } from "svelte";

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

async function assignRoute() {
  await runWorldCommand(() => assignShipToRoute("ship1", "earth-moon"));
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

function shipStatus(ship: Ship): string {
  if (ship.state.kind === "IdleAtBody") {
    return `At ${bodyName(ship.state.body_id)}`;
  }

  return `${bodyName(ship.state.from_body_id)} to ${bodyName(ship.state.to_body_id)}`;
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
      <div class="grid gap-4 md:grid-cols-[1fr_1fr_1.3fr]">
        {#each world.bodies as body}
          <section class="border border-white/10 bg-white/[0.03] p-4">
            <p class="text-xs uppercase text-slate-400">Body</p>
            <h2 class="mt-1 text-xl font-semibold">{body.name}</h2>
            <p class="mt-3 font-mono text-sm text-slate-400">{body.id}</p>
          </section>
        {/each}

        <section class="border border-white/10 bg-white/[0.03] p-4">
          <p class="text-xs uppercase text-slate-400">Route</p>
          <h2 class="mt-1 text-xl font-semibold">{world.routes[0]?.name}</h2>
          <p class="mt-3 text-sm text-slate-300">
            Duration: {world.routes[0]?.duration_ticks} ticks
          </p>
        </section>
      </div>

      <section class="border border-white/10 bg-white/[0.03] p-5">
        <div class="flex flex-wrap items-start justify-between gap-4">
          <div>
            <p class="text-xs uppercase text-slate-400">Ship</p>
            <h2 class="mt-1 text-2xl font-semibold">{world.ships[0]?.name}</h2>
            {#if world.ships[0]}
              <p class="mt-2 text-slate-300">{shipStatus(world.ships[0])}</p>
            {/if}
          </div>

          <div class="flex flex-wrap gap-3">
            <button
              id="simulation-assign-route"
              class="border border-accent bg-accent px-4 py-2 font-semibold text-deep disabled:cursor-not-allowed disabled:opacity-50"
              disabled={isBusy || world.ships[0]?.state.kind === "InTransit"}
              onclick={assignRoute}
              type="button"
            >
              Assign Earth -> Moon
            </button>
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
        </div>

        {#if world.ships[0]?.state.kind === "InTransit"}
          <div class="mt-6">
            <div class="mb-2 flex justify-between text-sm text-slate-300">
              <span>Progress</span>
              <span>
                {world.ships[0].state.progress_ticks} / {world.ships[0].state
                  .duration_ticks}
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
    {:else}
      <p class="text-slate-300">Loading world...</p>
    {/if}
  </section>
</main>
