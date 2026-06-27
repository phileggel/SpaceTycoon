const CREDITS_FORMATTER = new Intl.NumberFormat("en-US");

/** Render a credit amount with a `$` prefix and thousands separators. */
export function formatCredits(credits: number): string {
  return `$${CREDITS_FORMATTER.format(credits)}`;
}
