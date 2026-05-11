const DAY_MS = 24 * 60 * 60 * 1000;

export const ANKYVERSE_GENESIS_UNIX_SECONDS = 1_689_693_107;
export const SOJOURN_LENGTH_DAYS = 96;
export const GREAT_SLUMBER_LENGTH_DAYS = 21;
export const ANKYVERSE_CYCLE_LENGTH_DAYS = SOJOURN_LENGTH_DAYS + GREAT_SLUMBER_LENGTH_DAYS;

export type AnkyversePhase = "sojourn" | "great_slumber";

export type AnkyverseMoment = {
  genesisAt: string;
  cycleNumber: number;
  phase: AnkyversePhase;
  phaseDay: number;
  cycleDay: number;
  sojournNumber: number;
};

const GENESIS_MS = ANKYVERSE_GENESIS_UNIX_SECONDS * 1000;
const GENESIS_UTC_DAY_MS = startOfUtcDay(GENESIS_MS);

export function getAnkyverseMoment(now: Date = new Date()): AnkyverseMoment {
  const elapsedDays = Math.max(0, diffUtcDays(now.getTime(), GENESIS_UTC_DAY_MS));
  const cycleIndex = Math.floor(elapsedDays / ANKYVERSE_CYCLE_LENGTH_DAYS);
  const cycleDay = (elapsedDays % ANKYVERSE_CYCLE_LENGTH_DAYS) + 1;
  const cycleNumber = cycleIndex + 1;
  const phase: AnkyversePhase =
    cycleDay <= SOJOURN_LENGTH_DAYS ? "sojourn" : "great_slumber";
  const phaseDay =
    phase === "sojourn" ? cycleDay : cycleDay - SOJOURN_LENGTH_DAYS;

  return {
    genesisAt: new Date(GENESIS_MS).toISOString(),
    cycleNumber,
    phase,
    phaseDay,
    cycleDay,
    sojournNumber: cycleNumber,
  };
}

export function formatAnkyverseMoment(moment: AnkyverseMoment): string {
  const numeral = romanize(moment.sojournNumber);
  const phaseName = moment.phase === "sojourn" ? "Sojourn" : "Great Slumber";

  return `${phaseName} ${numeral} · Day ${moment.phaseDay}`;
}

function startOfUtcDay(ms: number): number {
  const date = new Date(ms);

  return Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate());
}

function diffUtcDays(aUtcMs: number, bUtcMs: number): number {
  return Math.floor((startOfUtcDay(aUtcMs) - startOfUtcDay(bUtcMs)) / DAY_MS);
}

function romanize(value: number): string {
  if (!Number.isFinite(value) || value < 1) {
    return "I";
  }

  const pairs: Array<[number, string]> = [
    [1000, "M"],
    [900, "CM"],
    [500, "D"],
    [400, "CD"],
    [100, "C"],
    [90, "XC"],
    [50, "L"],
    [40, "XL"],
    [10, "X"],
    [9, "IX"],
    [5, "V"],
    [4, "IV"],
    [1, "I"],
  ];
  let n = Math.floor(value);
  let out = "";

  for (const [amount, numeral] of pairs) {
    while (n >= amount) {
      out += numeral;
      n -= amount;
    }
  }

  return out;
}
