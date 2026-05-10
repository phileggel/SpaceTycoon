import { logger } from "@/infra/logger";
import { palette } from "@/ui/theme";
import { useEffect } from "react";

export function App() {
  useEffect(() => {
    logger.info("app mounted");
  }, []);

  return (
    <main>
      <h1>SpaceTycoon</h1>
      <p>
        Pre-V0 scaffolding · palette {palette.deep} / {palette.accent}
      </p>
    </main>
  );
}
