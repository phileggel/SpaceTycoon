import type { ReactNode } from "react";

interface ShellProps {
  children: ReactNode;
}

export function Shell({ children }: ShellProps) {
  return <main className="min-h-screen bg-deep text-slate-100">{children}</main>;
}
