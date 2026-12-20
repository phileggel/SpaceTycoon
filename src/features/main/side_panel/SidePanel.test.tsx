import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { SidePanel, type Tab } from "./SidePanel";

function Panel() {
  const [tab, setTab] = useState<Tab>("fleet");
  return (
    <SidePanel
      selected={tab}
      onSelect={setTab}
      tabs={{ fleet: <p>ships</p>, market: <p>prices</p>, lines: <p>routes</p> }}
      foot={<button type="button">build</button>}
    />
  );
}

function renderPanel() {
  render(<Panel />);
}

const CONTENT = { fleet: "ships", market: "prices", lines: "routes" } as const;

/** The one tab shown: its content is in sight, the others' is not. */
function expectShown(shown: keyof typeof CONTENT) {
  for (const [tab, content] of Object.entries(CONTENT)) {
    expect(screen.getByTestId(`main-tab-${tab}`)).toHaveAttribute(
      "aria-selected",
      String(tab === shown),
    );
    if (tab === shown) expect(screen.getByText(content)).toBeVisible();
    else expect(screen.getByText(content)).not.toBeVisible();
  }
}

describe("SidePanel", () => {
  it("LIN-067: opens on the fleet and shows the tab that is clicked", () => {
    renderPanel();
    expectShown("fleet");
    fireEvent.click(screen.getByTestId("main-tab-market"));
    expectShown("market");
    fireEvent.click(screen.getByTestId("main-tab-lines"));
    expectShown("lines");
  });

  it.each([
    ["ArrowRight", ["market", "lines", "fleet"]],
    ["ArrowLeft", ["lines", "market", "fleet"]],
    ["End", ["lines", "lines"]],
    ["Home", ["fleet"]],
  ] as const)("LIN-067: %s moves the tab and the focus along %j", (key, path) => {
    renderPanel();
    screen.getByTestId("main-tab-fleet").focus();
    for (const tab of path) {
      fireEvent.keyDown(document.activeElement as Element, { key });
      expectShown(tab);
      expect(screen.getByTestId(`main-tab-${tab}`)).toHaveFocus();
    }
  });

  it("LIN-067: any other key leaves the tab", () => {
    renderPanel();
    fireEvent.keyDown(screen.getByTestId("main-tab-fleet"), { key: "a" });
    expectShown("fleet");
  });

  it("LIN-067: the keyboard reaches each tab's content, to scroll it", () => {
    renderPanel();
    for (const tab of Object.keys(CONTENT)) {
      expect(screen.getByTestId(`main-panel-${tab}`)).toHaveAttribute("tabindex", "0");
    }
  });

  it("LIN-071: the foot is in sight under every tab", () => {
    renderPanel();
    for (const tab of Object.keys(CONTENT)) {
      fireEvent.click(screen.getByTestId(`main-tab-${tab}`));
      expect(screen.getByText("build")).toBeVisible();
    }
  });
});
