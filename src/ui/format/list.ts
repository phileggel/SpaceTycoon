const LIST_FORMATTER = new Intl.ListFormat("en-US", { style: "short", type: "unit" });

/** Join names for display with the locale's list separator ("A, B, C"). */
export function formatList(items: string[]): string {
  return LIST_FORMATTER.format(items);
}
