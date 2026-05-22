import {
  type Credits,
  type RouteEligibility,
  type Ship,
  type WorldSnapshot,
  advanceTick,
  assignShipToRoute,
  getWorldSnapshot,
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
 * gateway. All rules (tier ladder, eligibility, state machine) live
 * in the BE — this class never mirrors them. Display formatting is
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

  async assign(shipId: string, routeId: string) {
    await this.run(() => assignShipToRoute(shipId, routeId));
  }

  bodyName(bodyId: string): string {
    return this.world?.bodies.find((body) => body.id === bodyId)?.name ?? bodyId;
  }

  routeName(routeId: string): string {
    return this.world?.routes.find((route) => route.id === routeId)?.name ?? routeId;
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

  blockerReason(eligibility: RouteEligibility): string {
    const blocker = eligibility.blocker;
    if (!blocker) return "";
    switch (blocker.kind) {
      case "wrong-origin":
        return t("main.blocker.wrong-origin", { bodyName: this.bodyName(blocker.ship_body_id) });
      case "tier-too-low":
        return t("main.blocker.tier-too-low", { tier: blocker.route_min_tier });
      case "ship-busy":
        return t("main.blocker.ship-busy");
    }
  }

  eligibilityFor(routeId: string): RouteEligibility | undefined {
    return this.world?.route_eligibilities.find((elig) => elig.route_id === routeId);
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
