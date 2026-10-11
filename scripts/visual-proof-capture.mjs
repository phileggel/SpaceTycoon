#!/usr/bin/env node

/**
 * Captures the committed preview (`preview.html`, `src/__preview__/`), state by
 * state: `just visual-proof [state ...]`.
 *
 * Starts Vite on the preview port of `.claude/visual-proof.json`, opens the
 * preview once per theme and state (`?theme=dark&state={name}`), screenshots
 * the state's element, records any console error and stops Vite. With no state
 * named it captures every state the preview lists.
 *
 * Arguments: the states to capture, matching `#state-{name}` ids (default: all).
 *
 * Env contract (each optional):
 *   VP_NAME    — name leading the output filenames (default "Main")
 *   VP_OUT_DIR — output directory (default "screenshots"; /design-proposal
 *                writes to screenshots/design)
 *   VP_MASK    — comma-separated CSS selectors to mask in screenshots
 *   VP_SETTLE_MS — pause after the state's element appears, for the canvas's
 *                first frame (default 1500)
 *
 * Outputs (stdout reserved for future machine-readable output; progress and
 * warnings go to stderr):
 *   {VP_OUT_DIR}/{VP_NAME}-{scheme}-{state}.png per scheme×state combination.
 *   {VP_OUT_DIR}/.console-errors.json if any console errors were observed
 *   (removed at the start of each run, so it always describes the last one).
 *
 * Exit codes: 0 ok, 2 usage error (invalid config, env or state name), 1 when a
 * state could not be captured (the others still are) or Vite or Playwright
 * failed. A console error does not change the exit code: it is reported and
 * written to .console-errors.json.
 */

import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { chromium } from "playwright";
import { createServer } from "vite";

const CONFIG_FILE = ".claude/visual-proof.json";

const list = (value) => value.split(",").filter(Boolean);

let config;
try {
  config = JSON.parse(await readFile(CONFIG_FILE, "utf8"));
} catch (error) {
  console.error(`error: ${CONFIG_FILE} cannot be read: ${error.message}`);
  process.exit(2);
}
const PORT = config.vite_preview_port;
const HOST = config.vite_preview_host;
const SCHEMES = config.schemes ?? ["light", "dark"];
const NAME = process.env.VP_NAME || "Main";
const REQUESTED = process.argv.slice(2);
const OUT_DIR = process.env.VP_OUT_DIR || "screenshots";
const MASK_SELECTORS = list(process.env.VP_MASK || "");
const SETTLE_MS = Number(process.env.VP_SETTLE_MS || 1500);

if (!Number.isInteger(PORT) || typeof HOST !== "string" || HOST === "") {
  console.error(`error: ${CONFIG_FILE} must give vite_preview_port and vite_preview_host`);
  process.exit(2);
}
if (
  !Array.isArray(SCHEMES) ||
  SCHEMES.length === 0 ||
  SCHEMES.some((scheme) => scheme !== "light" && scheme !== "dark")
) {
  console.error(`error: schemes in ${CONFIG_FILE} takes "light" and/or "dark"`);
  process.exit(2);
}
if (!Number.isFinite(SETTLE_MS) || SETTLE_MS < 0) {
  console.error("error: VP_SETTLE_MS takes a number of milliseconds, zero or more");
  process.exit(2);
}

const ERRORS_FILE = `${OUT_DIR}/.console-errors.json`;
const consoleErrors = [];
await mkdir(OUT_DIR, { recursive: true });
// A report left by an earlier run would read as this run's.
await rm(ERRORS_FILE, { force: true });

const PREVIEW = `http://${HOST}:${PORT}/preview.html`;
let vite;
let browser;
try {
  // strictPort: a preview answering on another port would never be found.
  vite = await createServer({
    server: { port: PORT, host: HOST, strictPort: true },
    logLevel: "warn",
  });
  try {
    await vite.listen();
  } catch (error) {
    console.error(`error: Vite could not serve the preview on ${HOST}:${PORT}: ${error.message}`);
    await vite.close();
    process.exit(1);
  }

  browser = await chromium.launch({ args: ["--no-sandbox"] });

  // The preview without a state lists the states it has.
  const index = await browser.newPage();
  await index.goto(PREVIEW, { waitUntil: "domcontentloaded" });
  await index.locator("#preview-states").waitFor({ timeout: 10000 });
  const known = await index
    .locator("#preview-states [data-state]")
    .evaluateAll((items) => items.map((item) => item.dataset.state));
  await index.close();
  const unknown = REQUESTED.filter((state) => !known.includes(state));
  if (unknown.length > 0) {
    console.error(`error: no such state: ${unknown.join(", ")} (known: ${known.join(", ")})`);
    process.exitCode = 2;
  }
  const STATES = unknown.length > 0 ? [] : REQUESTED.length > 0 ? REQUESTED : known;

  for (const scheme of STATES.length > 0 ? SCHEMES : []) {
    const context = await browser.newContext({
      colorScheme: scheme,
      viewport: { width: 1600, height: 900 },
    });
    try {
      const page = await context.newPage();
      let state = "";

      page.on("console", (msg) => {
        if (msg.type() === "error") {
          consoleErrors.push({ scheme, state, text: msg.text() });
        }
      });

      const masks = MASK_SELECTORS.map((sel) => page.locator(sel));

      for (state of STATES) {
        const query = new URLSearchParams({ state });
        if (scheme === "dark") query.set("theme", "dark");
        const url = `${PREVIEW}?${query}`;
        try {
          await page.goto(url, { waitUntil: "domcontentloaded" });
          const el = page.locator(`#state-${state}`);
          await el.waitFor({ timeout: 10000 });
          await page.waitForTimeout(SETTLE_MS);
          const path = `${OUT_DIR}/${NAME}-${scheme}-${state}.png`;
          await el.screenshot({ path, mask: masks });
          console.error(`  → ${path}`);
        } catch (error) {
          // One state failing must not pass for a complete set.
          process.exitCode = 1;
          console.error(
            `  ✗ ${scheme}/${state} not captured (${url}): ${error.message.split("\n")[0]}`,
          );
        }
      }
    } finally {
      await context.close();
    }
  }
} finally {
  await browser?.close();
  await vite?.close();
  if (consoleErrors.length > 0) {
    console.error("\n⚠️  Console errors detected during capture:");
    for (const err of consoleErrors) {
      console.error(`  [${err.scheme}/${err.state}] ${err.text}`);
    }
    await writeFile(ERRORS_FILE, JSON.stringify(consoleErrors, null, 2));
  }
}
