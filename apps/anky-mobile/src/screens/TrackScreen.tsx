import { useEffect, useMemo, useState } from "react";
import { StyleSheet, View } from "react-native";
import type { NativeStackScreenProps } from "@react-navigation/native-stack";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import type { RootStackParamList } from "../../App";
import { ScreenBackground } from "../components/anky/ScreenBackground";
import { RootTabBar, RootTabName } from "../components/navigation/RootTabBar";
import { SojournMap } from "../components/sojourn/SojournMap";
import type { SojournMapAnky } from "../components/sojourn/SojournMap.types";
import { formatAnkyverseMoment, getAnkyverseMoment } from "../lib/ankyverse";
import {
  getCachedAnkySessionSummaries,
  listAnkySessionSummaries,
} from "../lib/ankySessionIndex";
import {
  getCachedSavedAnkyFiles,
  listSavedAnkyFiles,
  type SavedAnkyFile,
} from "../lib/ankyStorage";
import type { AnkySessionSummary } from "../lib/sojourn";
import { buildTrailDays, ensureTrailState, getTrailDay, type TrailState } from "../lib/trail";
import { useAnkyPresenceScreen } from "../presence/useAnkyPresenceScreen";

type Props = NativeStackScreenProps<RootStackParamList, "Track">;

export function TrackScreen({ navigation }: Props) {
  const insets = useSafeAreaInsets();
  const [files, setFiles] = useState<SavedAnkyFile[]>(() => getCachedSavedAnkyFiles());
  const [now, setNow] = useState(() => new Date());
  const [sessions, setSessions] = useState<AnkySessionSummary[]>(() =>
    getCachedAnkySessionSummaries(),
  );
  const [trailState, setTrailState] = useState<TrailState | null>(null);
  const currentDay = trailState == null ? 1 : getTrailDay(trailState.arrivedAt, now);
  const ankyverseSubtitle = useMemo(
    () => formatAnkyverseMoment(getAnkyverseMoment(now)),
    [now],
  );
  const mapDays = useMemo(
    () =>
      buildTrailDays({
        arrivedAt: trailState?.arrivedAt ?? now.toISOString(),
        files,
        now,
        sessions,
      }),
    [files, now, sessions, trailState?.arrivedAt],
  );

  useAnkyPresenceScreen({
    emotion: "walking",
    preferredMode: "sigil",
    sequence: "walk_right",
  });

  useEffect(() => {
    let mounted = true;

    async function load() {
      try {
        const [nextSessions, nextFiles] = await Promise.all([
          listAnkySessionSummaries(),
          listSavedAnkyFiles(),
        ]);
        const loadedAt = new Date();
        const nextTrailState = await ensureTrailState({
          now: loadedAt,
          sessions: nextSessions,
        });

        if (mounted) {
          setNow(loadedAt);
          setSessions(nextSessions);
          setFiles(nextFiles);
          setTrailState(nextTrailState);
        }
      } catch (error) {
        console.error(error);
        if (mounted) {
          const fallbackNow = new Date();

          setNow(fallbackNow);
          setTrailState({ version: 1, arrivedAt: fallbackNow.toISOString() });
        }
      }
    }

    void load();
    const unsubscribe = navigation.addListener("focus", () => {
      void load();
    });

    return () => {
      mounted = false;
      unsubscribe();
    };
  }, [navigation]);

  function openAnky(anky: SojournMapAnky) {
    if (anky.fileName != null) {
      navigation.navigate("Entry", { fileName: anky.fileName });
      return;
    }

    return;
  }

  function selectTab(tab: RootTabName) {
    if (tab === "Track") {
      return;
    }

    if (tab === "Write") {
      navigation.navigate("Write");
      return;
    }

    navigation.navigate("You");
  }

  return (
    <ScreenBackground safe={false} variant="plain">
      <View style={styles.shell}>
        <SojournMap
          bottomInset={108 + insets.bottom}
          currentDay={currentDay}
          days={mapDays}
          initialSelectedDay={currentDay}
          onPressAnky={openAnky}
          primarySubtitle={`Day ${currentDay}`}
          secondarySubtitle={ankyverseSubtitle}
          title="Your Trail"
        />
        <RootTabBar active="Track" onSelect={selectTab} />
      </View>
    </ScreenBackground>
  );
}

const styles = StyleSheet.create({
  shell: {
    flex: 1,
  },
});
