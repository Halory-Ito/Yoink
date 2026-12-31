import { expect, it } from "vite-plus/test";
import { getFreshnessPolicy } from "../../src/lib/query-freshness";

it("defaults to the standard policy", () => {
  expect(getFreshnessPolicy()).toEqual(getFreshnessPolicy("STANDARD"));
});

it.each([
  ["REALTIME", 0, 60_000],
  ["SHORT", 60_000, 300_000],
  ["STANDARD", 300_000, 900_000],
  ["LONG", 1_800_000, 3_600_000],
  ["STATIC", 86_400_000, 86_400_000],
  ["IMMUTABLE", Infinity, Infinity],
] as const)("applies the %s policy in milliseconds", (tier, staleTime, gcTime) => {
  expect(getFreshnessPolicy(tier)).toEqual({ staleTime, gcTime });
});
