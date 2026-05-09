// V0 palette — locked, see docs/asset-pipeline.md § Palette.
export const palette = {
  deep: "#0A1628",
  accent: "#FF8C42",
} as const;

export type Palette = typeof palette;
