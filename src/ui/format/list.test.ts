import { describe, expect, it } from "vitest";
import { formatList } from "./list";

describe("formatList", () => {
  it("joins names with the locale's list separator", () => {
    expect(formatList(["Pioneer", "Voyager", "Ship 3"])).toBe("Pioneer, Voyager, Ship 3");
  });

  it("returns a single name unchanged", () => {
    expect(formatList(["Pioneer"])).toBe("Pioneer");
  });
});
