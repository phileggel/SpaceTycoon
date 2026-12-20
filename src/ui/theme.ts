// One role per colour, see docs/asset-pipeline.md § Palette. Mirrors the
// `@theme` tokens of styles/index.css for what cannot read them (the canvas).
export const palette = {
  deep: "#0A1628",
  accent: "#FF8C42",
  gain: "#4ADE80",
  loss: "#F87171",
  transit: "#60A5FA",
  loading: "#C084FC",
  idle: "#94A3B8",
} as const;

export type Palette = typeof palette;
