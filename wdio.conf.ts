// The real-app run (FLOW-009): the built game, launched and driven through its
// window by WebDriver. `just e2e` builds it and runs `e2e/**/*.test.ts`.
//
// Needs, once per machine: `cargo install tauri-driver` and, on Linux,
// `webkit2gtk-driver` (WebKitWebDriver), `xvfb` and `dbus`.
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { connect } from "node:net";
import os from "node:os";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL(".", import.meta.url));

// The `[[bin]]` name of `src-tauri/Cargo.toml`, not the product name. Built by
// the Tauri CLI, which embeds the interface: a plain `cargo build` binary looks
// for the Vite dev server and shows a blank window.
const BINARY = resolve(ROOT, "src-tauri/target/debug/spacetycoon");

// Where `cargo install` puts tauri-driver; found on PATH when it is not there.
const CARGO_BIN = resolve(process.env.CARGO_HOME ?? resolve(os.homedir(), ".cargo"), "bin");
const TAURI_DRIVER = existsSync(resolve(CARGO_BIN, "tauri-driver"))
  ? resolve(CARGO_BIN, "tauri-driver")
  : "tauri-driver";

// WebdriverIO talks to tauri-driver on the first port; tauri-driver talks to
// the native driver on the second.
const DRIVER_PORT = 4444;
const NATIVE_PORT = 4445;

let driver: ChildProcess | undefined;
let stopping = false;
// The game keeps its saved game under the system's data folder: the run gets
// one of its own, so it never reads or writes a player's.
let dataHome: string | undefined;

/** Resolve once something accepts connections on `port`. */
function listening(port: number, patienceMs: number): Promise<void> {
  const deadline = Date.now() + patienceMs;
  return new Promise((done, fail) => {
    const attempt = () => {
      const socket = connect(port, "127.0.0.1");
      socket.once("connect", () => {
        socket.destroy();
        done();
      });
      socket.once("error", () => {
        socket.destroy();
        if (Date.now() > deadline) fail(new Error(`nothing listens on port ${port}`));
        else setTimeout(attempt, 100);
      });
    };
    attempt();
  });
}

/** Stop tauri-driver with the native driver and the game it started. */
function stopDriver(): void {
  stopping = true;
  if (driver?.pid === undefined) return;
  try {
    // The driver leads its own process group (`detached`): the whole group goes.
    process.kill(-driver.pid, "SIGTERM");
  } catch {
    // Already gone.
  }
}

function removeDataHome(): void {
  if (dataHome) rmSync(dataHome, { recursive: true, force: true });
  dataHome = undefined;
}

export const config: WebdriverIO.Config = {
  hostname: "127.0.0.1",
  port: DRIVER_PORT,
  logLevel: "warn",
  // What the runner and the driver said; CI keeps e2e-output/ as an artifact.
  outputDir: resolve(ROOT, "e2e-output"),
  framework: "mocha",
  specs: ["./e2e/**/*.test.ts"],
  maxInstances: 1,
  // A window that did not come up is tried once more before the run is red.
  specFileRetries: 1,
  capabilities: [
    {
      // WebKitWebDriver has no BiDi; without this the session is refused.
      "wdio:enforceWebDriverClassic": true,
      // @ts-expect-error a tauri-driver capability, unknown to the WebdriverIO types
      "tauri:options": { application: BINARY },
    },
  ],
  reporters: ["spec"],
  mochaOpts: { timeout: 180000 },

  onPrepare: () => {
    const built = spawnSync("npx", ["tauri", "build", "--debug", "--no-bundle"], {
      cwd: ROOT,
      stdio: "inherit",
    });
    if (built.status !== 0) throw new Error(`tauri build failed (exit ${built.status})`);
  },

  // tauri-driver must live in the worker that opens the session, hence here
  // and not in `onPrepare`.
  beforeSession: async () => {
    stopping = false;
    dataHome = mkdtempSync(resolve(os.tmpdir(), "spacetycoon-e2e-"));
    process.env.XDG_DATA_HOME = dataHome;
    process.env.RUST_LOG = "warn";
    driver = spawn(
      TAURI_DRIVER,
      ["--port", String(DRIVER_PORT), "--native-port", String(NATIVE_PORT)],
      { stdio: [null, process.stdout, process.stderr], detached: true },
    );
    driver.on("error", (error) => {
      console.error(`tauri-driver could not start (${TAURI_DRIVER}):`, error);
      process.exit(1);
    });
    driver.on("exit", (code) => {
      if (!stopping) {
        console.error(
          `tauri-driver stopped by itself, exit code ${code} — is port ${DRIVER_PORT} or ${NATIVE_PORT} taken?`,
        );
        process.exit(1);
      }
    });
    await listening(DRIVER_PORT, 15000);
  },

  // The folder goes once the game that writes in it has.
  afterSession: async () => {
    const gone = new Promise<void>((done) => {
      if (!driver || driver.exitCode !== null) done();
      else driver.once("exit", () => done());
    });
    stopDriver();
    await Promise.race([gone, new Promise((done) => setTimeout(done, 5000))]);
    removeDataHome();
  },
};

for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"] as const) {
  process.on(signal, () => {
    stopDriver();
    removeDataHome();
    process.exit(1);
  });
}
process.on("exit", () => {
  stopDriver();
  removeDataHome();
});
