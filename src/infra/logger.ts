// Frontend logger facade — F15 forbids direct console.* calls.
// V0 ships a console fallback; replace `emit` with a real sink
// (file logger via Tauri plugin, or remote) when needed.

type Level = "debug" | "info" | "warn" | "error";

export const logger = {
  debug: (...args: unknown[]) => emit("debug", args),
  info: (...args: unknown[]) => emit("info", args),
  warn: (...args: unknown[]) => emit("warn", args),
  error: (...args: unknown[]) => emit("error", args),
};

function emit(level: Level, args: unknown[]) {
  console[level](...args);
}
