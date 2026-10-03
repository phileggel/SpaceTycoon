#!/usr/bin/env node

/**
 * Playwright capture script for the /visual-proof skill.
 *
 * Reads environment variables, opens the project's Vite preview once per theme
 * and state (`?theme=dark&state={name}`), screenshots the state's element and
 * records any console errors. A preview may render every state on one page or
 * only the one named in the URL — the second is how a component that fetches
 * its own data is given a different mocked backend per state. Invoked from
 * `.claude/skills/visual-proof/SKILL.md` Step 5; not intended for direct CLI use.
 *
 * Env contract:
 *   VP_PORT   — Vite preview port (required)
 *   VP_HOST   — Vite preview host (required)
 *   VP_NAME   — component name for output filenames (required)
 *   VP_STATES — comma-separated state names matching `#state-{name}` ids (default: "idle")
 *   VP_MASK   — comma-separated CSS selectors to mask in screenshots (optional)
 *   VP_OUT_DIR — output directory (optional, default "screenshots";
 *                /design-proposal writes to screenshots/design)
 *   VP_SCHEMES — comma-separated themes to capture (optional, default "light,dark")
 *   VP_SETTLE_MS — pause after the state's element appears, for a canvas or an
 *                async first render (optional, default 300)
 *
 * Outputs (stdout reserved for future machine-readable output; progress and
 * warnings go to stderr):
 *   {VP_OUT_DIR}/{VP_NAME}-{scheme}-{state}.png per scheme×state combination.
 *   {VP_OUT_DIR}/.console-errors.json if any console errors were observed
 *   (removed at the start of each run, so it always describes the last one).
 *
 * Exit codes: 0 ok, 2 usage error (missing or invalid env), 1 when a state could
 * not be captured (the others still are) or Playwright failed.
 */

import { mkdir, rm, writeFile } from "node:fs/promises";
import { chromium } from "playwright";

const list = (value) => value.split(",").filter(Boolean);

const PORT = process.env.VP_PORT;
const HOST = process.env.VP_HOST;
const NAME = process.env.VP_NAME;
const STATES = list(process.env.VP_STATES || "idle");
const OUT_DIR = process.env.VP_OUT_DIR || "screenshots";
const MASK_SELECTORS = list(process.env.VP_MASK || "");
const SCHEMES = list(process.env.VP_SCHEMES || "light,dark");
const SETTLE_MS = Number(process.env.VP_SETTLE_MS || 300);

if (!PORT || !HOST || !NAME) {
  console.error("error: VP_PORT, VP_HOST, and VP_NAME are required");
  process.exit(2);
}
if (STATES.length === 0 || SCHEMES.length === 0) {
  console.error("error: VP_STATES and VP_SCHEMES must each name at least one value");
  process.exit(2);
}
if (SCHEMES.some((scheme) => scheme !== "light" && scheme !== "dark")) {
  console.error('error: VP_SCHEMES takes "light" and/or "dark"');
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

const browser = await chromium.launch({ args: ["--no-sandbox"] });
try {
  for (const scheme of SCHEMES) {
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
        const url = `http://${HOST}:${PORT}/preview.html?${query}`;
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
  await browser.close();
  if (consoleErrors.length > 0) {
    console.error("\n⚠️  Console errors detected during capture:");
    for (const err of consoleErrors) {
      console.error(`  [${err.scheme}/${err.state}] ${err.text}`);
    }
    await writeFile(ERRORS_FILE, JSON.stringify(consoleErrors, null, 2));
  }
}
