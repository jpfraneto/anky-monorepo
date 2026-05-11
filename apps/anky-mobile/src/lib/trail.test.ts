import { beforeEach, describe, expect, it, vi } from "vitest";

const fsMock = vi.hoisted(() => ({
  files: new Map<string, string>(),
}));

vi.mock("expo-file-system/legacy", () => ({
  documentDirectory: "file:///documents/",
  EncodingType: {
    UTF8: "utf8",
  },
  getInfoAsync: vi.fn(async (uri: string) => ({
    exists: fsMock.files.has(uri),
    isDirectory: false,
  })),
  makeDirectoryAsync: vi.fn(async () => undefined),
  readAsStringAsync: vi.fn(async (uri: string) => {
    const value = fsMock.files.get(uri);

    if (value == null) {
      throw new Error(`Missing mocked file: ${uri}`);
    }

    return value;
  }),
  writeAsStringAsync: vi.fn(async (uri: string, value: string) => {
    fsMock.files.set(uri, value);
  }),
}));

import type { AnkySessionSummary } from "./sojourn";
import { buildTrailDays, ensureTrailState, getTrailDay } from "./trail";

describe("personal trail", () => {
  beforeEach(() => {
    fsMock.files.clear();
  });

  it("creates arrivedAt on first call", async () => {
    const state = await ensureTrailState({
      now: new Date("2026-05-11T12:00:00.000Z"),
    });

    expect(state).toEqual({
      version: 1,
      arrivedAt: "2026-05-11T12:00:00.000Z",
    });
    expect(fsMock.files.get("file:///documents/anky/trail-state.json")).toContain(
      "2026-05-11T12:00:00.000Z",
    );
  });

  it("preserves an existing arrivedAt", async () => {
    fsMock.files.set(
      "file:///documents/anky/trail-state.json",
      JSON.stringify({ version: 1, arrivedAt: "2026-05-01T00:00:00.000Z" }),
    );

    const state = await ensureTrailState({
      now: new Date("2026-05-11T12:00:00.000Z"),
    });

    expect(state.arrivedAt).toBe("2026-05-01T00:00:00.000Z");
  });

  it("defaults existing installs to the earliest local session", async () => {
    const state = await ensureTrailState({
      now: new Date("2026-05-11T12:00:00.000Z"),
      sessions: [
        makeSession("newer", "2026-05-10T12:00:00.000Z", "daily_seal", 10),
        makeSession("older", "2026-05-08T23:30:00.000Z", "fragment", 8),
      ],
    });

    expect(state.arrivedAt).toBe("2026-05-08T23:30:00.000Z");
  });

  it("calculates personal trail days with UTC day boundaries", () => {
    const arrivedAt = "2026-05-08T23:30:00.000Z";

    expect(getTrailDay(arrivedAt, new Date("2026-05-08T23:59:59.999Z"))).toBe(1);
    expect(getTrailDay(arrivedAt, new Date("2026-05-09T00:00:00.000Z"))).toBe(2);
    expect(getTrailDay(arrivedAt, new Date("2026-05-10T12:00:00.000Z"))).toBe(3);
    expect(getTrailDay(arrivedAt, new Date("2026-05-07T12:00:00.000Z"))).toBe(1);
  });

  it("groups sessions by personal trail day instead of stored sojourn day", () => {
    const days = buildTrailDays({
      arrivedAt: "2026-05-08T12:00:00.000Z",
      now: new Date("2026-05-10T12:00:00.000Z"),
      sessions: [
        makeSession("a", "2026-05-08T13:00:00.000Z", "daily_seal", 70),
        makeSession("b", "2026-05-10T13:00:00.000Z", "extra_thread", 72),
      ],
    });

    expect(days).toHaveLength(3);
    expect(days[0].day).toBe(1);
    expect(days[0].ankyCount).toBe(1);
    expect(days[2].day).toBe(3);
    expect(days[2].ankyCount).toBe(1);
  });

  it("keeps incomplete sessions as Fragments in the UI model", () => {
    const days = buildTrailDays({
      arrivedAt: "2026-05-08T12:00:00.000Z",
      now: new Date("2026-05-08T13:00:00.000Z"),
      sessions: [makeSession("fragment", "2026-05-08T12:30:00.000Z", "fragment", 70)],
    });

    expect(days).toHaveLength(1);
    expect(days[0].ankyCount).toBe(0);
    expect(days[0].fragmentCount).toBe(1);
    expect(days[0].ankys[0]).toMatchObject({
      kind: "fragment",
      title: "Fragment",
    });
  });

  it("always returns at least day 1", () => {
    expect(
      buildTrailDays({
        arrivedAt: "2026-05-08T12:00:00.000Z",
        now: new Date("2026-05-07T12:00:00.000Z"),
      }),
    ).toHaveLength(1);
  });
});

function makeSession(
  id: string,
  createdAt: string,
  kind: AnkySessionSummary["kind"],
  sojournDay: number,
): AnkySessionSummary {
  return {
    id,
    createdAt,
    kind,
    sessionHash: id.padEnd(64, "a").slice(0, 64),
    sojournDay,
  };
}
