import { describe, expect, it } from "vitest";

import {
  ANKYVERSE_GENESIS_UNIX_SECONDS,
  formatAnkyverseMoment,
  getAnkyverseMoment,
} from "./ankyverse";

const DAY_MS = 24 * 60 * 60 * 1000;
const GENESIS_MS = ANKYVERSE_GENESIS_UNIX_SECONDS * 1000;

describe("Ankyverse cosmology", () => {
  it("starts at Sojourn I day 1 on the genesis UTC day", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS))).toMatchObject({
      cycleNumber: 1,
      phase: "sojourn",
      phaseDay: 1,
      cycleDay: 1,
      sojournNumber: 1,
    });
  });

  it("keeps day 96 inside Sojourn I", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS + 95 * DAY_MS))).toMatchObject({
      cycleNumber: 1,
      phase: "sojourn",
      phaseDay: 96,
      cycleDay: 96,
    });
  });

  it("moves day 97 into Great Slumber I day 1", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS + 96 * DAY_MS))).toMatchObject({
      cycleNumber: 1,
      phase: "great_slumber",
      phaseDay: 1,
      cycleDay: 97,
    });
  });

  it("keeps cycle day 117 in Great Slumber I day 21", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS + 116 * DAY_MS))).toMatchObject({
      cycleNumber: 1,
      phase: "great_slumber",
      phaseDay: 21,
      cycleDay: 117,
    });
  });

  it("starts Sojourn II after one full cycle", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS + 117 * DAY_MS))).toMatchObject({
      cycleNumber: 2,
      phase: "sojourn",
      phaseDay: 1,
      cycleDay: 1,
      sojournNumber: 2,
    });
  });

  it("clamps dates before genesis to Sojourn I day 1", () => {
    expect(getAnkyverseMoment(new Date(GENESIS_MS - 10 * DAY_MS))).toMatchObject({
      cycleNumber: 1,
      phase: "sojourn",
      phaseDay: 1,
      cycleDay: 1,
      sojournNumber: 1,
    });
  });

  it("formats Sojourn and Great Slumber labels", () => {
    expect(formatAnkyverseMoment(getAnkyverseMoment(new Date(GENESIS_MS)))).toBe(
      "Sojourn I · Day 1",
    );
    expect(
      formatAnkyverseMoment(getAnkyverseMoment(new Date(GENESIS_MS + 96 * DAY_MS))),
    ).toBe("Great Slumber I · Day 1");
  });
});
