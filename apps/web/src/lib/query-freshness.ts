const minute = 60_000;
const hour = 60 * minute;

export const STALE_TIME = {
  REALTIME: 0,
  SHORT: minute,
  STANDARD: 5 * minute,
  LONG: 30 * minute,
  STATIC: 24 * hour,
  IMMUTABLE: Infinity,
} as const;

export type FreshnessTier = keyof typeof STALE_TIME;

export const GC_TIME = {
  REALTIME: minute,
  SHORT: 5 * minute,
  STANDARD: 15 * minute,
  LONG: hour,
  STATIC: 24 * hour,
  IMMUTABLE: Infinity,
} as const satisfies Record<FreshnessTier, number>;

export function getFreshnessPolicy(tier: FreshnessTier = "STANDARD") {
  return { staleTime: STALE_TIME[tier], gcTime: GC_TIME[tier] };
}
