import { formatCount } from "./count";

/** Render a credit amount with a `$` prefix and thousands separators. */
export function formatCredits(credits: number): string {
  return `$${formatCount(credits)}`;
}
