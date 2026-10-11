import type { Capability } from "@/bindings";
import { describe, expect, it } from "vitest";
import { capabilityNames, withCapabilities } from "./capabilities";
import { t } from "./index";

describe("capabilityNames", () => {
  it("SHB-069: names each capability from the translations, in the order given", () => {
    expect(capabilityNames(["atmospheric", "deep-space"])).toBe("Atmospheric, Deep space");
    expect(capabilityNames(["deep-space"])).toBe("Deep space");
  });

  it("names nothing when there is none", () => {
    expect(capabilityNames([])).toBe("");
  });
});

describe("withCapabilities", () => {
  it("SHB-070: follows a label with what goes with it, or leaves it alone", () => {
    expect(withCapabilities("Engine", ["atmospheric"])).toBe("Engine · Atmospheric");
    expect(withCapabilities("Engine", [])).toBe("Engine");
  });
});

// Every capability the backend can send: `tsc` refuses this record the day
// the set grows without it.
const EVERY_CAPABILITY: Record<Capability, true> = { atmospheric: true, "deep-space": true };

describe("capability translations", () => {
  it.each(Object.keys(EVERY_CAPABILITY))("names %s", (capability) => {
    const key = `common.capability.${capability}`;
    expect(t(key)).not.toBe(key);
  });
});
