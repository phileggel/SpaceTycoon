import {
  type Credits,
  type EligibilityBlocker,
  type LineEligibility,
  type Ship,
  type WorldSnapshot,
  advanceTick,
  assignShipToLine,
  getWorldSnapshot,
  unassignShip,
} from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";

const CREDITS_FORMATTER = new Intl.NumberFormat("en-US");

export function formatCredits(credits: Credits): string {
  return `$${CREDITS_FORMATTER.format(credits)}`;
}

/**
 * Reactive viewmodel for the main game page. Holds the latest world
 * snapshot, busy + error state, and exposes thin actions over the
 * gateway. All rules (tier ladder, line eligibility, state machine)
 * live in the BE — this class never mirrors them. Display formatting is
 * limited to lookups + i18n.
 */
export class MainState {
  world = $state<WorldSnapshot | null>(null);
  errorMessage = $state<string | null>(null);
  isBusy = $state(false);

  async refresh() {
    await this.run(getWorldSnapshot);
  }

  async tick() {
    await this.run(advanceTick);
  }

  async assignToLine(shipId: string, lineId: string) {
    await this.run(() => assignShipToLine(shipId, lineId));
  }

  async unassign(shipId: string) {
    await this.run(() => unassignShip(shipId));
  }

  bodyName(bodyId: string): string {
    return this.world?.bodies.find((body) => body.id === bodyId)?.name ?? bodyId;
  }

  routeName(routeId: string): string {
    return this.world?.routes.find((route) => route.id === routeId)?.name ?? routeId;
  }

  lineName(lineId: string): string {
    return this.world?.lines.find((line) => line.id === lineId)?.name ?? lineId;
  }

  shipStatus(ship: Ship): string {
    switch (ship.state.kind) {
      case "IdleAtBody":
        return t("main.ship.idle-at", { bodyName: this.bodyName(ship.state.body_id) });
      case "Loading":
        return t("main.ship.loading-at", {
          bodyName: this.bodyName(ship.state.body_id),
          routeName: this.routeName(ship.state.route_id),
        });
      case "InTransit":
        return t("main.ship.in-transit", {
          fromName: this.bodyName(ship.state.from_body_id),
          toName: this.bodyName(ship.state.to_body_id),
        });
    }
  }

  /**
   * Pure presenter: blocker kind → i18n key (F27). The component renders
   * `t(blockerReason(b), blockerParams(b))`.
   */
  blockerReason(blocker: EligibilityBlocker): string {
    switch (blocker.kind) {
      case "ship-not-at-line-stop":
        return "main.blocker.ship-not-at-line-stop";
      case "tier-too-low":
        return "main.blocker.tier-too-low";
      case "ship-busy":
        return "main.blocker.ship-busy";
    }
  }

  /** i18n interpolation params for a blocker's reason key. */
  blockerParams(blocker: EligibilityBlocker): Record<string, string | number> {
    switch (blocker.kind) {
      case "ship-not-at-line-stop":
        return { bodyName: this.bodyName(blocker.ship_body_id) };
      case "tier-too-low":
        return { tier: blocker.required_tier };
      case "ship-busy":
        return {};
    }
  }

  eligibilityFor(lineId: string): LineEligibility | undefined {
    return this.world?.line_eligibilities.find((elig) => elig.line_id === lineId);
  }

  private async run(command: () => Promise<WorldSnapshot>) {
    this.isBusy = true;
    this.errorMessage = null;
    try {
      this.world = await command();
    } catch (error) {
      this.errorMessage = error instanceof Error ? error.message : "World command failed";
      logger.error("world command failed", { error });
    } finally {
      this.isBusy = false;
    }
  }
}
