import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { palette } from "./theme";

type Rgb = [number, number, number];

function rgb(hex: string): Rgb {
  return [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16)) as Rgb;
}

/** Relative luminance, then contrast ratio, as WCAG 2 defines them. */
function luminance(colour: Rgb): number {
  const [r, g, b] = colour.map((channel) => {
    const c = channel / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: Rgb, b: Rgb): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (light + 0.05) / (dark + 0.05);
}

const { deep, ...roles } = palette;
/** A panel: white at 3 % over the background, the lightest surface text sits on. */
const panel = rgb(deep).map((channel) => channel + 0.03 * (255 - channel)) as Rgb;

describe("palette", () => {
  it.each(Object.entries(roles))("#123: %s reads at 4.5 to 1 or more on a panel", (_role, hex) => {
    expect(contrast(rgb(hex), panel)).toBeGreaterThanOrEqual(4.5);
  });

  it("#123: holds the same colours as the stylesheet", () => {
    const css = readFileSync("src/styles/index.css", "utf8");
    const tokens = [...css.matchAll(/--color-(\w+): (#[0-9a-f]{6});/g)];
    expect(Object.fromEntries(tokens.map(([, role, hex]) => [role, hex?.toUpperCase()]))).toEqual(
      palette,
    );
  });
});
