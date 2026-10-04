const COUNT_FORMATTER = new Intl.NumberFormat("en-US");

/** Render a whole quantity with thousands separators. */
export function formatCount(count: number): string {
  return COUNT_FORMATTER.format(count);
}
