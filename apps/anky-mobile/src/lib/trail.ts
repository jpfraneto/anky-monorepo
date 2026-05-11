import * as FileSystem from "expo-file-system/legacy";

import type { SavedAnkyFile } from "./ankyStorage";
import { ensureAnkyDirectory, getAnkyDirectoryUri } from "./ankyStorage";
import type { AnkySessionSummary } from "./sojourn";
import { getRiteDurationMs, isCompleteRawAnky } from "./thread/threadLogic";
import { parseAnky } from "./ankyProtocol";
import type { SojournMapAnky, SojournMapDay } from "../components/sojourn/SojournMap.types";

const DAY_MS = 24 * 60 * 60 * 1000;
const TRAIL_STATE_FILE = "trail-state.json";
const avatarDefault = { uri: "" };

export type TrailState = {
  version: 1;
  arrivedAt: string;
};

export type EnsureTrailStateOptions = {
  now?: Date;
  sessions?: AnkySessionSummary[];
};

export type BuildTrailDaysOptions = {
  arrivedAt: string;
  files?: SavedAnkyFile[];
  now?: Date;
  sessions?: AnkySessionSummary[];
};

export async function readTrailState(): Promise<TrailState | null> {
  await ensureAnkyDirectory();

  const uri = getTrailStateUri();
  const info = await FileSystem.getInfoAsync(uri);

  if (!info.exists) {
    return null;
  }

  const raw = await FileSystem.readAsStringAsync(uri, {
    encoding: FileSystem.EncodingType.UTF8,
  });

  return parseTrailState(raw);
}

export async function ensureTrailState({
  now = new Date(),
  sessions = [],
}: EnsureTrailStateOptions = {}): Promise<TrailState> {
  const existing = await readTrailState();

  if (existing != null) {
    return existing;
  }

  const arrivedAt = getEarliestSessionCreatedAt(sessions) ?? now.toISOString();
  const state: TrailState = {
    version: 1,
    arrivedAt,
  };

  await FileSystem.writeAsStringAsync(getTrailStateUri(), JSON.stringify(state, null, 2), {
    encoding: FileSystem.EncodingType.UTF8,
  });

  return state;
}

export function getTrailDay(arrivedAt: string, now: Date = new Date()): number {
  const arrivedAtMs = Date.parse(arrivedAt);

  if (!Number.isFinite(arrivedAtMs)) {
    return 1;
  }

  const diff = diffUtcDays(now.getTime(), arrivedAtMs);

  return Math.max(1, diff + 1);
}

export function getTrailDayForDate(arrivedAt: string, date: string | Date): number {
  const value = date instanceof Date ? date : new Date(date);

  if (!Number.isFinite(value.getTime())) {
    return 1;
  }

  return getTrailDay(arrivedAt, value);
}

export function buildTrailDays({
  arrivedAt,
  files = [],
  now = new Date(),
  sessions = [],
}: BuildTrailDaysOptions): SojournMapDay[] {
  const currentTrailDay = getTrailDay(arrivedAt, now);
  const filesByHash = new Map(files.map((file) => [file.hash, file]));
  const sessionsByHash = new Map(
    sessions
      .filter((session) => session.sessionHash != null)
      .map((session) => [session.sessionHash!, session]),
  );
  const days = Array.from({ length: Math.max(1, currentTrailDay) }, (_, index): SojournMapDay => ({
    ankyCount: 0,
    ankys: [],
    day: index + 1,
    fragmentCount: 0,
    isCurrent: index + 1 === currentTrailDay,
    isFuture: false,
  }));

  sessions.forEach((session) => {
    const day = getTrailDayForDate(arrivedAt, session.createdAt);

    if (day < 1 || day > currentTrailDay) {
      return;
    }

    const file = session.sessionHash == null ? undefined : filesByHash.get(session.sessionHash);
    const anky = mapSessionToTrailAnky({
      day,
      file,
      index: days[day - 1].ankys.length,
      session,
    });

    days[day - 1].ankys.push(anky);
  });

  files.forEach((file) => {
    if (sessionsByHash.has(file.hash)) {
      return;
    }

    const parsed = parseAnky(file.raw);

    if (parsed.startedAt == null) {
      return;
    }

    const createdAt = new Date(parsed.startedAt).toISOString();
    const day = getTrailDayForDate(arrivedAt, createdAt);

    if (day < 1 || day > currentTrailDay) {
      return;
    }

    const session: AnkySessionSummary = {
      id: file.hash,
      createdAt,
      durationMs: getRiteDurationMs(parsed) ?? undefined,
      kind: isCompleteRawAnky(file.raw) ? "extra_thread" : "fragment",
      localFileUri: file.uri,
      reflectionId: file.artifactKinds.includes("reflection") ? file.hash : undefined,
      sealedOnchain: file.sealCount > 0,
      sessionHash: file.hash,
      sojournDay: day,
    };

    days[day - 1].ankys.push(
      mapSessionToTrailAnky({
        day,
        file,
        index: days[day - 1].ankys.length,
        session,
      }),
    );
  });

  return days.map((day) => {
    const ankys = day.ankys.sort(
      (left, right) => Date.parse(left.createdAt) - Date.parse(right.createdAt),
    );

    return {
      ...day,
      ankyCount: ankys.filter((anky) => anky.kind === "anky").length,
      ankys,
      fragmentCount: ankys.filter((anky) => anky.kind === "fragment").length,
    };
  });
}

function mapSessionToTrailAnky({
  day,
  file,
  index,
  session,
}: {
  day: number;
  file?: SavedAnkyFile;
  index: number;
  session: AnkySessionSummary;
}): SojournMapAnky {
  const durationMs = file == null ? session.durationMs : getRiteDurationMs(parseAnky(file.raw)) ?? undefined;
  const isFragment = session.kind === "fragment" || (file != null && !isCompleteRawAnky(file.raw));
  const sessionHash = session.sessionHash ?? file?.hash;
  const firstLine =
    firstVisibleLine(file?.preview) ??
    (isFragment
      ? "you began writing here."
      : "open this Anky to remember what was written.");

  return {
    avatar: resolveAvatar(file),
    createdAt: session.createdAt,
    day,
    durationLabel: buildDurationLabel({ durationMs, isFragment }),
    fileName: file?.fileName,
    firstLine,
    id: sessionHash ?? session.id,
    kind: isFragment ? "fragment" : "anky",
    sessionHash,
    title: isFragment ? "Fragment" : buildAnkyTitle({ firstLine, index }),
  };
}

function buildDurationLabel({
  durationMs,
  isFragment,
}: {
  durationMs?: number;
  isFragment: boolean;
}): string {
  const minutes = durationMs == null ? 8 : Math.max(1, Math.round(durationMs / 60000));

  return isFragment ? `Fragment • ${minutes} min` : `${minutes} min`;
}

function buildAnkyTitle({ firstLine, index }: { firstLine: string; index: number }): string {
  const words = firstLine
    .replace(/[^\p{L}\p{N}\s'-]/gu, "")
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 4);

  if (words.length >= 2) {
    return words.join(" ");
  }

  return index === 0 ? "Anky" : `Anky ${index + 1}`;
}

function firstVisibleLine(value?: string): string | null {
  if (value == null) {
    return null;
  }

  const line = value
    .split("\n")
    .map((item) => item.trim())
    .find((item) => item.length > 0);

  return line == null ? null : line;
}

function resolveAvatar(file?: SavedAnkyFile) {
  if (file?.imageUri != null && file.imageUri.trim().length > 0) {
    return { uri: file.imageUri };
  }

  return avatarDefault;
}

function getEarliestSessionCreatedAt(sessions: AnkySessionSummary[]): string | null {
  const timestamps = sessions
    .map((session) => Date.parse(session.createdAt))
    .filter(Number.isFinite)
    .sort((left, right) => left - right);

  return timestamps.length === 0 ? null : new Date(timestamps[0]).toISOString();
}

function parseTrailState(raw: string): TrailState | null {
  try {
    const parsed = JSON.parse(raw) as Partial<TrailState>;

    if (
      parsed.version === 1 &&
      typeof parsed.arrivedAt === "string" &&
      Number.isFinite(Date.parse(parsed.arrivedAt))
    ) {
      return {
        version: 1,
        arrivedAt: new Date(parsed.arrivedAt).toISOString(),
      };
    }
  } catch {
    return null;
  }

  return null;
}

function getTrailStateUri(): string {
  return `${getAnkyDirectoryUri()}${TRAIL_STATE_FILE}`;
}

function startOfUtcDay(ms: number): number {
  const date = new Date(ms);

  return Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate());
}

function diffUtcDays(aUtcMs: number, bUtcMs: number): number {
  return Math.floor((startOfUtcDay(aUtcMs) - startOfUtcDay(bUtcMs)) / DAY_MS);
}
