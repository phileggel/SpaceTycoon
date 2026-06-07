<script lang="ts">
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { onMount } from "svelte";
import { MainState, formatCredits } from "./main.svelte";

const PLAYER_SHIP_ID = "ship1";

const state = new MainState();

onMount(() => {
  logger.info("main mounted");
  void state.refresh();
});

function ship() {
  return state.world?.ships[0];
}

/** The line a ship is currently running, if any (Loading / InTransit). */
function assignedLineId(shipState: NonNullable<ReturnType<typeof ship>>["state"]): string | null {
  return shipState.kind === "IdleAtBody" ? null : shipState.line_id;
}
</script>

<section class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8">
  <header class="flex flex-wrap items-end justify-between gap-4 border-b border-white/10 pb-5">
    <div>
      <p class="text-sm font-semibold uppercase tracking-wide text-accent">
        {t("shell.app.subtitle")}
      </p>
      <h1 class="mt-1 text-3xl font-bold">{t("shell.app.title")}</h1>
    </div>
    <div class="flex items-stretch gap-3">
      <div class="rounded border border-accent/40 px-4 py-2 text-right">
        <p class="text-xs uppercase text-slate-400">{t("main.credits.label")}</p>
        <p class="text-2xl font-bold text-accent">
          {state.world ? formatCredits(state.world.credits) : "-"}
        </p>
      </div>
      <div class="rounded border border-accent/40 px-4 py-2 text-right">
        <p class="text-xs uppercase text-slate-400">{t("main.tick.label")}</p>
        <p class="text-2xl font-bold text-accent">{state.world?.tick ?? "-"}</p>
      </div>
    </div>
  </header>

  {#if state.errorMessage}
    <p
      role="alert"
      class="border border-red-400/60 bg-red-950/40 px-4 py-3 text-sm text-red-100"
    >
      {state.errorMessage}
    </p>
  {/if}

  {#if state.world}
    <div class="grid gap-4 md:grid-cols-3">
      {#each state.world.bodies as body (body.id)}
        <section class="border border-white/10 bg-white/[0.03] p-4">
          <p class="text-xs uppercase text-slate-400">{t("main.body.label")}</p>
          <h2 class="mt-1 text-xl font-semibold">{body.name}</h2>
          <p class="mt-3 font-mono text-sm text-slate-400">{body.id}</p>
        </section>
      {/each}
    </div>

    {#if ship()}
      {@const currentShip = ship()!}
      {@const lineId = assignedLineId(currentShip.state)}
      <section class="border border-white/10 bg-white/[0.03] p-5">
        <div class="flex flex-wrap items-start justify-between gap-4">
          <div>
            <p class="text-xs uppercase text-slate-400">{t("main.ship.label")}</p>
            <h2 class="mt-1 text-2xl font-semibold">
              {currentShip.name}
              <span
                aria-label={currentShip.class}
                class="ml-2 border border-accent/40 px-2 py-0.5 text-xs font-mono uppercase text-accent"
              >
                {currentShip.class}
              </span>
            </h2>
            <p data-testid="main-ship-status" class="mt-2 text-slate-300">
              {#if lineId}<span class="text-accent">{state.lineName(lineId)}</span> — {/if}{state.shipStatus(
                currentShip,
              )}
            </p>
          </div>

          <div class="flex items-center gap-3">
            {#if lineId}
              <button
                id="main-unassign-{currentShip.id}"
                data-testid="main-unassign-{currentShip.id}"
                class="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:opacity-50"
                disabled={state.isBusy}
                onclick={() => state.unassign(currentShip.id)}
                type="button"
              >
                {t("main.lines.unassign")}
              </button>
            {/if}
            <button
              id="simulation-advance-tick"
              class="border border-white/20 px-4 py-2 font-semibold text-slate-100 disabled:cursor-not-allowed disabled:opacity-50"
              disabled={state.isBusy}
              onclick={() => state.tick()}
              type="button"
            >
              {t("main.ship.advance-tick")}
            </button>
          </div>
        </div>

        {#if currentShip.state.kind === "InTransit"}
          <div class="mt-6">
            <div class="mb-2 flex justify-between text-sm text-slate-300">
              <span>{t("main.ship.progress")}</span>
              <span>
                {currentShip.state.progress_ticks} / {currentShip.state.duration_ticks}
              </span>
            </div>
            <div class="h-3 border border-white/10 bg-black/30">
              <div
                class="h-full bg-accent"
                style:width={`${(currentShip.state.progress_ticks / currentShip.state.duration_ticks) * 100}%`}
              ></div>
            </div>
          </div>
        {/if}
      </section>
    {/if}

    <section class="border border-white/10 bg-white/[0.03] p-5">
      <p class="text-xs uppercase text-slate-400">{t("main.lines.label")}</p>
      <ul class="mt-3 grid gap-3 md:grid-cols-2">
        {#each state.world.lines as line (line.id)}
          {@const eligibility = state.eligibilityFor(line.id)}
          {@const blocker = eligibility?.blocker ?? null}
          <li class="flex flex-wrap items-center justify-between gap-3 border border-white/10 p-3">
            <div>
              <p class="font-semibold">{line.name}</p>
              <p class="mt-1 font-mono text-xs text-slate-400">
                {t("main.lines.legs", { count: line.route_ids.length })}
              </p>
              {#if blocker}
                <p
                  data-testid="main-blocker-reason-{line.id}"
                  class="mt-1 text-xs text-slate-500"
                >
                  {t(state.blockerReason(blocker), state.blockerParams(blocker))}
                </p>
              {/if}
            </div>
            <button
              id="main-assign-{line.id}"
              data-testid="main-assign-{line.id}"
              class="border border-accent bg-accent px-3 py-1.5 text-sm font-semibold text-deep disabled:cursor-not-allowed disabled:border-white/20 disabled:bg-transparent disabled:text-slate-500"
              disabled={state.isBusy || !eligibility?.eligible}
              onclick={() => state.assignToLine(PLAYER_SHIP_ID, line.id)}
              type="button"
            >
              {t("main.lines.assign")}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p class="text-slate-300">{t("main.world.loading")}</p>
  {/if}
</section>
