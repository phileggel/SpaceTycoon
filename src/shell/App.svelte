<script lang="ts">
import { logger } from "@/infra/logger";
import { palette } from "@/ui/theme";
import { onMount } from "svelte";

onMount(() => {
  logger.info("app mounted");
});
</script>

<main class="p-8">
  <h1 class="text-2xl font-bold">SpaceTycoon</h1>
  <p>Pre-V0 scaffolding · palette {palette.deep} / {palette.accent}</p>
</main>
