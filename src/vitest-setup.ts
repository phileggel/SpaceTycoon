// Vitest global setup: extends `expect` with jest-dom matchers
// (`toBeDisabled`, `toBeInTheDocument`, …) and runs Testing Library cleanup
// after each test (replaces the @testing-library/svelte vite plugin's
// auto-cleanup now that globals are disabled).
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(cleanup);
