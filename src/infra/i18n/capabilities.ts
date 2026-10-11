import { formatList } from "@/ui/format/list";
import { t } from "./index";

/**
 * Capabilities by the names the player reads, as one list: the backend reports
 * identifiers, in its own order, and the interface only names them (SHB-069).
 */
export function capabilityNames(capabilities: readonly string[]): string {
  return formatList(capabilities.map((capability) => t(`common.capability.${capability}`)));
}

/**
 * A label followed by the capabilities that go with it, or the label alone
 * when there are none (SHB-070).
 */
export function withCapabilities(label: string, capabilities: readonly string[]): string {
  if (capabilities.length === 0) return label;
  return t("common.capability.with", { label, capabilities: capabilityNames(capabilities) });
}
