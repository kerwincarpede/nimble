import { ownValues, setRuleValue, type Gaps } from "../tiling";
import type { ZoneSpacing } from "./presets";

export function spacingValues(spacing: ZoneSpacing | undefined): Partial<Gaps> {
  return spacing ? ownValues({ ...spacing }) : {};
}

export function spacedGaps(gaps: Gaps, spacing: ZoneSpacing | undefined): Gaps {
  return { ...gaps, ...spacingValues(spacing) };
}

export function setSpacing(spacing: ZoneSpacing | undefined, key: keyof Gaps, value: number | null): ZoneSpacing {
  const { inner, outer } = setRuleValue({ ...spacing }, key, value);
  return { ...(inner !== undefined && { inner }), ...(outer !== undefined && { outer }) };
}
