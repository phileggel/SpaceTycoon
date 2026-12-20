import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  previewBuild: vi.fn(),
  buildShip: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { BuildPreview, EngineSpec, PayloadSpec } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { BuildView } from "./BuildView";

const ENGINE: EngineSpec = {
  id: "chemical-mk1",
  brand: "Tsiolkovsky Dynamics",
  model: "TD-1 Pioneer",
  mark: "Mk I",
  power: 1,
  capabilities: ["atmospheric"],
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
  blocker: null,
};

function renderView(credits: number, onClose = vi.fn()) {
  render(
    <BuildView
      engineCatalog={[ENGINE]}
      payloadCatalog={[PAYLOAD]}
      credits={credits}
      inDebt={false}
      onClose={onClose}
    />,
  );
  return onClose;
}

describe("the builder's balance", () => {
  it.each([
    [false, -1, "text-slate-100"],
    [true, 1, "text-loss"],
  ])("SHB-071: reported in debt %s, the balance of %i is in %s", (inDebt, credits, colour) => {
    const { container } = render(
      <BuildView
        engineCatalog={[ENGINE]}
        payloadCatalog={[PAYLOAD]}
        credits={credits}
        inDebt={inDebt}
        onClose={vi.fn()}
      />,
    );

    expect(container.querySelector("#build-credits")).toHaveClass(colour);
  });
});

// SHB-070: an engine is offered with what it gives, or without any.
describe("the builder's engine list", () => {
  it("says what each engine gives, and nothing for an engine that gives none", () => {
    render(
      <BuildView
        engineCatalog={[ENGINE, { ...ENGINE, id: "inert", capabilities: [] }]}
        payloadCatalog={[PAYLOAD]}
        credits={0}
        inDebt={false}
        onClose={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByTestId("build-slot-engine"));

    expect(screen.getByTestId("build-option-chemical-mk1")).toHaveTextContent(
      "Tsiolkovsky Dynamics TD-1 Pioneer Mk I · power 1 · Atmospheric",
    );
    expect(screen.getByTestId("build-option-inert").textContent).toBe(
      "Tsiolkovsky Dynamics TD-1 Pioneer Mk I · power 1",
    );
  });
});

// Open each slot's picker and choose its single option; the preview fires once
// both blocks are filled.
async function selectBothBlocks() {
  fireEvent.click(screen.getByTestId("build-slot-engine"));
  fireEvent.click(screen.getByTestId("build-option-chemical-mk1"));
  fireEvent.click(screen.getByTestId("build-slot-payload"));
  fireEvent.click(screen.getByTestId("build-option-passenger-1"));
  await screen.findByTestId("build-characteristics");
}

beforeEach(() => vi.clearAllMocks());

describe("BuildView", () => {
  it("starts with empty slots and no characteristics", () => {
    renderView(1_000_000);
    expect(screen.getByTestId("build-slot-engine")).toHaveTextContent("Choose an engine");
    expect(screen.getByTestId("build-slot-payload")).toHaveTextContent("Choose a payload");
    expect(screen.queryByTestId("build-characteristics")).not.toBeInTheDocument();
  });

  it("fills a slot from its picker and shows the backend characteristics", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    renderView(1_000_000);

    await selectBothBlocks();

    expect(gateway.previewBuild).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
    expect(screen.getByTestId("build-slot-engine")).toHaveTextContent("TD-1 Pioneer");
    expect(screen.getByTestId("build-characteristics").textContent).toContain("$570,000");
  });

  it("builds and closes the view when affordable", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockResolvedValue(undefined);
    const onClose = renderView(1_000_000);

    await selectBothBlocks();
    const buildBtn = screen.getByTestId("build-confirm");
    expect(buildBtn).not.toBeDisabled();
    fireEvent.click(buildBtn);

    await vi.waitFor(() => {
      expect(gateway.buildShip).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
      expect(onClose).toHaveBeenCalled();
    });
  });

  it("cancels without building", () => {
    const onClose = renderView(1_000_000);

    fireEvent.click(screen.getByTestId("build-cancel"));

    expect(onClose).toHaveBeenCalled();
    expect(gateway.buildShip).not.toHaveBeenCalled();
  });

  it("disables Build with the unaffordable reason when the backend blocks it", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue({
      ...PREVIEW,
      blocker: { kind: "insufficient-credits", required: 570000, available: 100 },
    });
    renderView(100);

    await selectBothBlocks();

    expect(screen.getByTestId("build-confirm")).toBeDisabled();
    expect(screen.getByTestId("build-reason").textContent).toBe("Not enough credits");
  });

  it("keeps the view open when the build is rejected", async () => {
    vi.mocked(gateway.previewBuild).mockResolvedValue(PREVIEW);
    vi.mocked(gateway.buildShip).mockRejectedValue(new Error("InsufficientCredits"));
    const onClose = renderView(1_000_000);

    await selectBothBlocks();
    fireEvent.click(screen.getByTestId("build-confirm"));

    await screen.findByRole("alert");
    expect(onClose).not.toHaveBeenCalled();
  });
});
