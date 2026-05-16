<script lang="ts">
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();
</script>

<main class="min-h-screen bg-deep text-slate-100">
  {@render children()}
</main>
