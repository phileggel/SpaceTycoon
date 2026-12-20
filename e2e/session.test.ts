import { $, browser, expect } from "@wdio/globals";

/**
 * One game session in the real window (FLOW-009): the built game, its own
 * backend and clock, driven by the clicks a player makes. The backend's rules
 * are proven by `src-tauri/tests/game_session.rs`; this proves the window
 * starts, shows what the backend sends and sends what the player asks.
 *
 * Elements are found by id and states by the controls they offer, never by
 * wording (E4). The clock is the real one, so every wait is on a state that
 * lasts seconds: the ship runs on Slow, one tick a second.
 */

const SHIP = "ship1";
const LINE = "earth-station-shuttle";
const MOON_RUN = "station-moon-run";
const PROGRESS = `#main-ship-progress-${SHIP}`;
const POLL = 100;

async function tick(): Promise<number> {
  return Number(await $("#main-tick").getText());
}

async function waitForTick(reached: (tick: number) => boolean, what: string): Promise<number> {
  let seen = Number.NaN;
  await browser.waitUntil(
    async () => {
      seen = await tick();
      return reached(seen);
    },
    { timeout: 30000, interval: POLL, timeoutMsg: `the tick never reached: ${what}` },
  );
  return seen;
}

/** The speed the backend last answered: the control shows nothing of its own. */
async function selected(speed: string): Promise<boolean> {
  return (await $(`#simulation-speed-${speed}`).getAttribute("aria-checked")) === "true";
}

async function select(speed: string): Promise<void> {
  await $(`#simulation-speed-${speed}`).click();
  await browser.waitUntil(() => selected(speed), {
    timeout: 5000,
    interval: POLL,
    timeoutMsg: `the speed never became ${speed}`,
  });
}

/** No command was refused: a refusal shows as an alert. */
async function nothingRefused(): Promise<void> {
  expect(await $('[role="alert"]').isExisting()).toBe(false);
}

/**
 * Stop the clock while the ship is under way. A tick already due can still
 * land after the pause, and with it the ship: the world must be seen at rest
 * with the ship in transit, or the clock is restarted and the next leg taken.
 */
async function pauseInTransit(): Promise<void> {
  for (let attempt = 0; attempt < 4; attempt++) {
    await select("slow");
    await $(PROGRESS).waitForExist({ timeout: 30000, interval: POLL });
    await select("pause");
    const stoppedAt = await tick();
    await browser.pause(1500);
    if ((await tick()) === stoppedAt && (await $(PROGRESS).isExisting())) return;
  }
  throw new Error("the ship was never caught in transit with the clock stopped");
}

describe("a game session in the real window", () => {
  it("starts, runs a ship, takes it off its line, saves and loads", async () => {
    // The game opens paused on the starting world, with nothing saved.
    await $(`#main-ship-${SHIP}`).waitForExist({ timeout: 30000 });
    expect(await tick()).toBe(0);
    await browser.waitUntil(() => selected("pause"), {
      timeout: 5000,
      interval: POLL,
      timeoutMsg: "the game did not open paused",
    });
    await $("#main-load").waitForExist({ timeout: 5000 });
    expect(await $("#main-load").isEnabled()).toBe(false);
    // The ship says what it can do and its line what it needs.
    await $(`#main-ship-capability-${SHIP}-atmospheric`).waitForDisplayed({ timeout: 5000 });
    await $("#main-tab-lines").click();
    await $(`#main-line-requires-${LINE}`).waitForDisplayed({ timeout: 5000 });
    // The Moon run is there too, and the starting ship is told why it cannot take it.
    await $(`#main-line-requires-${MOON_RUN}`).waitForDisplayed({ timeout: 5000 });
    await $("#main-tab-fleet").click();
    await $(`#main-blocker-reason-${SHIP}-${MOON_RUN}`).waitForDisplayed({ timeout: 5000 });
    expect(await $(`#main-assign-${SHIP}-${MOON_RUN}`).isEnabled()).toBe(false);

    // A new game can pay for its first freighter (SHB-054).
    await $("#build-fab").click();
    await $("#shipyard-build-view").waitForExist({ timeout: 5000 });
    await $("#build-slot-payload").click();
    await $("#build-option-freight-1").waitForExist({ timeout: 5000 });
    await $("#build-option-freight-1").click();
    await $("#build-slot-engine").click();
    await $("#build-option-chemical-mk1").waitForExist({ timeout: 5000 });
    await $("#build-option-chemical-mk1").click();
    await $("#build-confirm").waitForEnabled({ timeout: 5000 });
    await $("#build-confirm").click();
    await $("#shipyard-build-view").waitForExist({ timeout: 5000, reverse: true });
    await $("#main-ship-ship2").waitForExist({ timeout: 5000 });
    await nothingRefused();
    const startingCredits = await $("#main-credits").getText();

    // The ship takes the line it is offered and the clock is started.
    await $(`#main-assign-${SHIP}-${LINE}`).click();
    await $(`#main-unassign-${SHIP}`).waitForExist({ timeout: 5000 });
    await select("slow");
    await waitForTick((now) => now > 0, "past zero");
    await nothingRefused();

    // It leaves — its progress is on screen — and arrives; by then the credits
    // have moved from where the game started.
    await $(PROGRESS).waitForExist({ timeout: 30000, interval: POLL });
    await $(PROGRESS).waitForExist({ timeout: 30000, interval: POLL, reverse: true });
    expect(await $("#main-credits").getText()).not.toBe(startingCredits);

    // Taken off its line in transit: it says it will park, then parks and can
    // be scrapped.
    await pauseInTransit();
    await $(`#main-unassign-${SHIP}`).click();
    await $(`#main-parking-${SHIP}`).waitForExist({ timeout: 5000 });
    await $(`#main-unassign-${SHIP}`).waitForExist({ timeout: 5000, reverse: true });
    await nothingRefused();
    await select("fast");
    await $(`#main-scrap-${SHIP}`).waitForExist({ timeout: 30000 });
    await $(`#main-parking-${SHIP}`).waitForExist({ timeout: 5000, reverse: true });

    // The build view pauses the world while it is open, and gives the speed
    // back when it closes.
    await $("#build-fab").click();
    await $("#shipyard-build-view").waitForExist({ timeout: 5000 });
    const composingAt = await tick();
    await browser.pause(1500);
    expect(await tick()).toBe(composingAt);
    await $("#build-cancel").click();
    await $("#shipyard-build-view").waitForExist({ timeout: 5000, reverse: true });
    await waitForTick((now) => now > composingAt, "past the build view");
    await nothingRefused();

    // The game is saved, goes on, and a load brings the saved tick back,
    // paused. The status line says the tick the slot was saved at — the one
    // number in it — which is the tick a load restores (SAV-020).
    await $("#main-save").click();
    await browser.waitUntil(() => $("#main-load").isEnabled(), {
      timeout: 5000,
      interval: POLL,
      timeoutMsg: "nothing to load after a save",
    });
    await $("#main-save-status").waitForExist({ timeout: 5000 });
    let savedAt = Number.NaN;
    await browser.waitUntil(
      async () => {
        savedAt = Number((await $("#main-save-status").getText()).match(/\d+/)?.[0]);
        return !Number.isNaN(savedAt);
      },
      { timeout: 5000, interval: POLL, timeoutMsg: "the status never said the saved tick" },
    );
    await waitForTick((now) => now >= savedAt + 4, "four ticks after the save");
    // The confirmation takes the place of Load and moves nothing else (SAV-060).
    const bar = async () => [
      await $("#main-save").getLocation("x"),
      await $("#simulation-speed-pause").getLocation("x"),
    ];
    const before = [...(await bar()), await $("#main-load").getLocation("x")];
    await $("#main-load").click();
    await $("#main-load-confirm").waitForExist({ timeout: 5000 });
    expect([...(await bar()), await $("#main-load-confirm").getLocation("x")]).toEqual(before);
    // The main view fits the window: the page has nothing to scroll (LIN-066).
    expect(
      await browser.execute(
        () => document.documentElement.scrollHeight <= document.documentElement.clientHeight,
      ),
    ).toBe(true);
    await $("#main-load-confirm").click();
    await waitForTick((now) => now === savedAt, "the saved tick");
    await browser.waitUntil(() => selected("pause"), {
      timeout: 5000,
      interval: POLL,
      timeoutMsg: "a loaded game did not come back paused",
    });
    await nothingRefused();
  });
});
