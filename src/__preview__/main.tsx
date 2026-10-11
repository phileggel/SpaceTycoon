import App from "@/App";
import { mockIPC } from "@tauri-apps/api/mocks";
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../styles/index.css";
import { BUILD_PREVIEW, PAUSED, type PreviewState, STATES } from "./fixtures";

/**
 * The preview `just visual-proof` captures: the real app over a mocked backend,
 * one state per page (`preview.html?state=<name>`). Without a state it lists
 * them, which is also how the capture learns their names.
 */

/** Answer every command from the state's fixture; a refusal is thrown as the wire sends it. */
function mockBackend(state: PreviewState) {
  mockIPC(
    (command) => {
      const refusal = state.refusals?.[command];
      if (refusal) throw refusal;
      switch (command) {
        case "get_world_snapshot":
          if (state.world === null) throw { code: "UnknownError" };
          return state.world;
        case "get_save_slot":
        case "save_game":
          return state.slot;
        case "set_sim_speed":
        case "begin_build":
        case "end_build":
        case "load_game":
          return PAUSED;
        case "preview_build":
          return BUILD_PREVIEW;
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );
}

const CLICK_WAIT_MS = 5000;

/**
 * Resolve once an enabled element with this id is on screen, or with `null`
 * when the wait is given up. An id that never shows fails by name.
 */
function enabled(id: string, isCancelled: () => boolean): Promise<HTMLElement | null> {
  const deadline = performance.now() + CLICK_WAIT_MS;
  return new Promise((resolve, reject) => {
    const look = () => {
      const element = document.getElementById(id);
      if (isCancelled()) resolve(null);
      else if (element && !(element as HTMLButtonElement).disabled) resolve(element);
      else if (performance.now() > deadline)
        reject(new Error(`preview: #${id} never became clickable`));
      else requestAnimationFrame(look);
    };
    look();
  });
}

function Preview({ name, state }: { name: string; state: PreviewState }) {
  // The capture waits for `#state-<name>`: it appears once the clicks are done.
  const [ready, setReady] = useState(false);
  useEffect(() => {
    let cancelled = false;
    (async () => {
      for (const id of state.clicks ?? []) {
        const element = await enabled(id, () => cancelled);
        if (element === null) return;
        element.click();
      }
      if (!cancelled) setReady(true);
    })().catch((error: Error) => console.error(error.message));
    return () => {
      cancelled = true;
    };
  }, [state]);
  return (
    <div id={ready ? `state-${name}` : undefined}>
      <App />
    </div>
  );
}

function Index() {
  return (
    <ul id="preview-states" className="p-6">
      {Object.keys(STATES).map((name) => (
        <li key={name} data-state={name}>
          <a href={`?state=${name}`}>{name}</a>
        </li>
      ))}
    </ul>
  );
}

const root = document.getElementById("root");
if (!root) throw new Error("Root element not found");

const name = new URLSearchParams(window.location.search).get("state");
const state = name === null ? undefined : STATES[name];
if (state) mockBackend(state);

createRoot(root).render(
  <StrictMode>
    {name !== null && state ? <Preview name={name} state={state} /> : <Index />}
  </StrictMode>,
);
