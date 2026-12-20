import { type RefObject, useEffect, useRef } from "react";

/** A ref for a row that comes into sight when it is chosen (LIN-073). */
export function useInSight<T extends HTMLElement>(chosen: boolean): RefObject<T | null> {
  const row = useRef<T>(null);
  useEffect(() => {
    if (chosen) row.current?.scrollIntoView({ block: "nearest" });
  }, [chosen]);
  return row;
}
