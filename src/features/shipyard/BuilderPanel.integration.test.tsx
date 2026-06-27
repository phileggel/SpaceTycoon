import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  previewBuild: vi.fn(),
  buildShip: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { BuildPreview, EngineSpec, PayloadSpec, WorldSnapshot } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { BuilderPanel } from "./BuilderPanel";

const ENGINE: EngineSpec = {
  id: "chemical-mk1",
  brand: "Tsiolkovsky Dynamics",
  model: "TD-1 Pioneer",
  mark: "Mk I",
  power: 1,
  tier: "ferry",
  build_cost: 400000,
};

const PAYLOAD: PayloadSpec = {
  id: "passenger-1",
  payload_type: "passenger",
  size: 1,
  capacity: 10,
  build_cost: 170000,
};

const PREVIEW: BuildPreview = {
  speed: 1,
  capacity: 10,
  build_cost: 570000,
  maintenance_per_tick: 25,
  fuel_per_leg: 200,
};

function renderPanel(credits: number, onBuilt = vi.fn()) {
  render(
    <BuilderPanel
      engineCatalog={[ENGINE]}
      payloadCatalog={[PAYLOAD]}
      credits={credits}
      onBuilt={onBuilt}
    />,
  );
  return onBuilt;
}

async function openAndSelect() {
  fireEvent.click(screen.getByTestId("shipyard-toggle"));
  fireEvent.change(screen.getByTestId("shipyard-engine"), { target: { value: "chemical-mk1" } });
  fireEvent.change(screen.getByTestId("shipyard-payload"), { target: { value: "passenger-1" } });
  // Preview is fetched asynchronously once both blocks are chosen.
  await screen.findByTestId("shipyard-preview");
}

beforeEach(() => vi.clearAllMocks());

describe("BuilderPanel", () => {
  it("keeps the builder collapsed until the toggle is clicked", () => {
    renderPanel(1_000_000);
    expect(screen.queryByTestId("shipyard-engine")).not.toBeInTheDocument();

    fireEvent.click(screen.getByTestId("shipyard-toggle"));
    expect(screen.getByTestId("shipyard-engine")).toBeInTheDocument();
  });

  it("shows the backend preview once both blocks are selected", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    renderPanel(1_000_000);

    await openAndSelect();

    expect(gateway.previewBuild).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
    const preview = screen.getByTestId("shipyard-preview");
    expect(preview.textContent).toContain("$570,000");
  });

  it("enables Build and forwards the snapshot when affordable", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockResolvedValue({ tick: 1 } as unknown as WorldSnapshot);
    const onBuilt = renderPanel(1_000_000);

    await openAndSelect();
    const buildBtn = screen.getByTestId("shipyard-build");
    expect(buildBtn).not.toBeDisabled();

    fireEvent.click(buildBtn);
    await vi.waitFor(() => {
      expect(gateway.buildShip).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
      expect(onBuilt).toHaveBeenCalled();
    });
  });

  it("disables Build with the unaffordable reason when credits are short", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    renderPanel(100);

    await openAndSelect();

    expect(screen.getByTestId("shipyard-build")).toBeDisabled();
    expect(screen.getByTestId("shipyard-build-reason").textContent).toBe("Not enough credits");
  });
});
