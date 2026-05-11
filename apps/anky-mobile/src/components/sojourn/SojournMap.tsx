import { useEffect, useMemo, useRef, useState } from "react";
import {
  Image,
  ImageBackground,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  useWindowDimensions,
  View,
} from "react-native";

import {
  getMapKingdomForDay,
  sojournMapTokens,
} from "../../theme/sojournMapTokens";
import type { SojournMapAnky, SojournMapDay } from "./SojournMap.types";

type Props = {
  bottomInset?: number;
  currentDay: number;
  days: SojournMapDay[];
  initialSelectedDay?: number;
  onPressAnky?: (anky: SojournMapAnky) => void;
  onSelectDay?: (day: SojournMapDay) => void;
  primarySubtitle?: string;
  secondarySubtitle?: string;
  sojournLength?: number;
  sojournNumber?: number;
  title?: string;
};

const background = require("../../../assets/map-background.png");
const SERIF = Platform.select({ android: "serif", default: "Georgia", ios: "Georgia" });

export function SojournMap({
  bottomInset = 0,
  currentDay,
  days,
  initialSelectedDay,
  onPressAnky,
  onSelectDay,
  primarySubtitle,
  secondarySubtitle,
  sojournLength = 96,
  sojournNumber = 9,
  title,
}: Props) {
  const scrollRef = useRef<ScrollView>(null);
  const { height } = useWindowDimensions();
  const fallbackDay = useMemo(
    (): SojournMapDay => ({
      ankyCount: 0,
      ankys: [],
      day: Math.max(1, currentDay),
      fragmentCount: 0,
      isCurrent: true,
      isFuture: false,
    }),
    [currentDay],
  );
  const displayDays = days.length === 0 ? [fallbackDay] : days;
  const [selectedDayNumber, setSelectedDayNumber] = useState(initialSelectedDay ?? currentDay);
  const orderedDays = useMemo(() => [...displayDays].sort((a, b) => b.day - a.day), [displayDays]);
  const initialScrollYRef = useRef<number | null>(null);

  if (initialScrollYRef.current == null) {
    const index = orderedDays.findIndex((day) => day.day === selectedDayNumber);

    initialScrollYRef.current =
      index < 0
        ? 0
        : Math.max(0, index * sojournMapTokens.dayNode.rowHeight - height * 0.23);
  }
  const selectedDay = useMemo(
    () =>
      displayDays.find((day) => day.day === selectedDayNumber) ??
      displayDays.find((day) => day.day === currentDay) ??
      displayDays[0],
    [currentDay, displayDays, selectedDayNumber],
  );

  function scrollToDay(dayNumber: number, animated: boolean) {
    const index = orderedDays.findIndex((day) => day.day === dayNumber);

    if (index < 0) {
      return;
    }

    scrollRef.current?.scrollTo({
      animated,
      y: Math.max(0, index * sojournMapTokens.dayNode.rowHeight - height * 0.23),
    });
  }

  function selectDay(day: SojournMapDay) {
    setSelectedDayNumber(day.day);
    onSelectDay?.(day);
  }

  function travelToToday() {
    const today = displayDays.find((day) => day.day === currentDay);

    if (today == null) {
      return;
    }

    selectDay(today);
    setTimeout(() => scrollToDay(currentDay, true), 40);
  }

  useEffect(() => {
    setSelectedDayNumber(currentDay);
    const timer = setTimeout(() => scrollToDay(currentDay, false), 40);

    return () => clearTimeout(timer);
  }, [currentDay]);

  return (
    <ImageBackground resizeMode="cover" source={background} style={styles.background}>
      <View style={styles.container}>
        <View style={styles.header}>
          <Text style={styles.title}>{title ?? `Sojourn ${romanize(sojournNumber)}`}</Text>
          <Text style={styles.subtitle}>
            {primarySubtitle ?? `Day ${currentDay} of ${sojournLength}`}
          </Text>
          {secondarySubtitle == null ? null : (
            <Text style={styles.secondarySubtitle}>{secondarySubtitle}</Text>
          )}
          <View style={styles.headerOrnament}>
            <View style={styles.headerLine} />
            <View style={styles.headerDiamond} />
            <View style={styles.headerLine} />
          </View>
        </View>

        <View style={styles.mapArea}>
          <ScrollView
            contentOffset={{ x: 0, y: initialScrollYRef.current }}
            ref={scrollRef}
            contentContainerStyle={styles.scrollContent}
            showsVerticalScrollIndicator={false}
          >
            <View style={styles.centerLine} />
            {orderedDays.map((day) => (
              <DayRow
                currentDay={currentDay}
                day={day}
                isSelected={selectedDay?.day === day.day}
                key={day.day}
                onPress={() => selectDay(day)}
              />
            ))}
          </ScrollView>

          {selectedDay != null && selectedDay.day !== currentDay ? (
            <Pressable
              accessibilityLabel="return to today"
              accessibilityRole="button"
              onPress={travelToToday}
              style={({ pressed }) => [styles.mapTodayButton, pressed && styles.pressed]}
            >
              <Text style={styles.mapTodayButtonText}>return to today</Text>
            </Pressable>
          ) : null}
        </View>

        {selectedDay == null ? null : (
          <SelectedDayPanel
            bottomInset={bottomInset}
            currentDay={currentDay}
            day={selectedDay}
            maxHeight={height * 0.5}
            onPressAnky={onPressAnky}
          />
        )}
      </View>
    </ImageBackground>
  );
}

function DayRow({
  currentDay,
  day,
  isSelected,
  onPress,
}: {
  currentDay: number;
  day: SojournMapDay;
  isSelected: boolean;
  onPress: () => void;
}) {
  const { color } = getMapKingdomForDay(day.day);
  const fragmentCount = day.fragmentCount ?? 0;
  const hasAnkys = day.ankyCount > 0;
  const hasFragments = fragmentCount > 0;
  const hasAnyWriting = hasAnkys || hasFragments;
  const isFuture = day.day > currentDay;
  const size = isSelected
    ? sojournMapTokens.dayNode.sizeSelected
    : hasAnkys
      ? sojournMapTokens.dayNode.sizeWritten
      : hasFragments
        ? sojournMapTokens.dayNode.sizeWritten - 10
      : sojournMapTokens.dayNode.sizeFuture;

  return (
    <View style={styles.dayRow}>
      <AnkyCountLabel
        color={color}
        count={day.ankyCount}
        fragmentCount={fragmentCount}
        selected={isSelected}
      />

      <Pressable
        accessibilityLabel={`day ${day.day}${
          hasAnyWriting
            ? `, ${day.ankyCount} ankys, ${fragmentCount} fragments`
            : ", no ankys"
        }`}
        accessibilityRole="button"
        onPress={onPress}
        style={({ pressed }) => [
          styles.dayNode,
          {
            borderColor: withAlpha(color, hasAnyWriting || isSelected ? "E6" : "52"),
            height: size,
            shadowColor: color,
            width: size,
          },
          hasAnkys && {
            backgroundColor: withAlpha(color, "13"),
            shadowOpacity: 0.55,
            shadowRadius: 12,
          },
          !hasAnkys && hasFragments && {
            backgroundColor: withAlpha(color, "09"),
            opacity: 0.72,
            shadowOpacity: 0.22,
            shadowRadius: 8,
          },
          isFuture && !hasAnyWriting && styles.futureDay,
          isSelected && {
            backgroundColor: withAlpha(color, "24"),
            shadowOpacity: 0.95,
            shadowRadius: 24,
          },
          pressed && styles.pressed,
        ]}
      >
        <Text style={[styles.dayNodeText, isSelected && styles.dayNodeTextSelected]}>
          {day.day}
        </Text>
      </Pressable>

      <View style={styles.dayRowRightSpacer} />
    </View>
  );
}

function AnkyCountLabel({
  color,
  count,
  fragmentCount,
  selected,
}: {
  color: string;
  count: number;
  fragmentCount: number;
  selected: boolean;
}) {
  return (
    <View style={styles.dotRail}>
      {count > 0 ? (
        <Text style={[styles.ankyCount, { color, transform: [{ scale: selected ? 1.08 : 1 }] }]}>
          {count}
        </Text>
      ) : fragmentCount > 0 ? (
        <Text style={[styles.fragmentCount, { color }]}>•</Text>
      ) : null}
    </View>
  );
}

function SelectedDayPanel({
  bottomInset,
  currentDay,
  day,
  maxHeight,
  onPressAnky,
}: {
  bottomInset: number;
  currentDay: number;
  day: SojournMapDay;
  maxHeight: number;
  onPressAnky?: (anky: SojournMapAnky) => void;
}) {
  const completeAnkys = day.ankys.filter((anky) => anky.kind === "anky");
  const fragments = day.ankys
    .filter((anky) => anky.kind === "fragment")
    .sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt));
  const hasWriting = completeAnkys.length > 0 || fragments.length > 0;
  const panelHeight = Math.min(maxHeight, 230 + bottomInset);
  const summaryLabel = getDaySummaryLabel(completeAnkys.length, fragments.length);

  return (
    <View
      style={[
        styles.panel,
        {
          height: panelHeight,
          maxHeight,
          paddingBottom: sojournMapTokens.spacing.lg + bottomInset,
        },
      ]}
    >
      <View style={styles.panelTopLine} />
      <Text style={styles.panelTitle}>Day {day.day}</Text>
      <Text style={styles.panelSummary}>{summaryLabel}</Text>

      {!hasWriting ? (
        <View style={styles.emptyState}>
          <Text style={styles.emptyTitle}>{getEmptyDayTitle(day, currentDay)}</Text>
          <Text style={styles.emptyCopy}>{getEmptyDayCopy(day, currentDay)}</Text>
          <Text style={styles.emptyCopy}>write when the day calls.</Text>
        </View>
      ) : (
        <ScrollView
          contentContainerStyle={styles.dayListContent}
          nestedScrollEnabled
          showsVerticalScrollIndicator={false}
          style={styles.dayList}
        >
          {completeAnkys.length > 0 ? (
            <View style={styles.ankySection}>
              <SectionDivider
                label={`${completeAnkys.length} ${completeAnkys.length === 1 ? "Anky" : "Ankys"}`}
              />
              {completeAnkys.map((anky) => (
                <AnkyPanelRow anky={anky} key={anky.id} onPress={() => onPressAnky?.(anky)} />
              ))}
            </View>
          ) : null}

          {fragments.length > 0 ? (
            <View style={styles.fragmentSection}>
              <SectionDivider
                label={`${fragments.length} ${fragments.length === 1 ? "Fragment" : "Fragments"}`}
              />
              {fragments.map((fragment) => (
                <FragmentPanelRow
                  fragment={fragment}
                  key={fragment.id}
                  onPress={() => onPressAnky?.(fragment)}
                />
              ))}
            </View>
          ) : null}
        </ScrollView>
      )}
    </View>
  );
}

function AnkyPanelRow({
  anky,
  onPress,
}: {
  anky: SojournMapAnky;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={({ pressed }) => [styles.ankyCard, pressed && styles.ankyCardPressed]}
    >
      <Image
        accessibilityIgnoresInvertColors
        source={anky.avatar}
        style={styles.ankyAvatar}
      />
      <View style={styles.ankyTextBlock}>
        <Text numberOfLines={1} style={styles.ankyTitle}>
          {anky.title}
        </Text>
        <Text numberOfLines={1} style={styles.ankyMeta}>
          {anky.durationLabel}
        </Text>
        <Text numberOfLines={1} style={styles.ankyPreview}>
          {anky.firstLine}
        </Text>
      </View>
      <Text style={styles.openGlyph}>›</Text>
    </Pressable>
  );
}

function FragmentPanelRow({
  fragment,
  onPress,
}: {
  fragment: SojournMapAnky;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={({ pressed }) => [styles.fragmentRow, pressed && styles.ankyCardPressed]}
    >
      <View style={styles.fragmentTextBlock}>
        <Text numberOfLines={1} style={styles.fragmentMeta}>
          {formatFragmentMeta(fragment)}
        </Text>
        <Text numberOfLines={1} style={styles.fragmentPreview}>
          {fragment.firstLine}
        </Text>
      </View>
      <Text style={styles.fragmentOpenGlyph}>›</Text>
    </Pressable>
  );
}

function SectionDivider({ label }: { label: string }) {
  return (
    <View style={styles.sectionDivider}>
      <View style={styles.sectionLine} />
      <Text style={styles.sectionTitle}>{label}</Text>
      <View style={styles.sectionLine} />
    </View>
  );
}

function formatFragmentMeta(fragment: SojournMapAnky): string {
  const duration = fragment.durationLabel.match(/\d+\s+min/)?.[0] ?? "Fragment";
  const words = countWords(fragment.firstLine);

  return `${duration} · ${words} ${words === 1 ? "word" : "words"}`;
}

function countWords(value: string): number {
  const words = value
    .replace(/[^\p{L}\p{N}\s'-]/gu, "")
    .split(/\s+/)
    .filter(Boolean);

  return words.length;
}

function getEmptyDayTitle(day: SojournMapDay, currentDay: number): string {
  if (day.isFuture) {
    return "not open yet";
  }

  return "quiet day";
}

function getEmptyDayCopy(day: SojournMapDay, currentDay: number): string {
  if (day.isFuture) {
    return "this day has not arrived.";
  }

  return "nothing here yet";
}

function getDaySummaryLabel(ankyCount: number, fragmentCount: number): string {
  const parts = [
    ankyCount > 0 ? `${ankyCount} ${ankyCount === 1 ? "Anky" : "Ankys"}` : null,
    fragmentCount > 0
      ? `${fragmentCount} ${fragmentCount === 1 ? "Fragment" : "Fragments"}`
      : null,
  ].filter(Boolean);

  return parts.length === 0 ? "quiet day" : parts.join(" · ");
}

function withAlpha(hex: string, alpha: string) {
  return `${hex}${alpha}`;
}

function romanize(value: number) {
  const pairs: Array<[number, string]> = [
    [10, "X"],
    [9, "IX"],
    [5, "V"],
    [4, "IV"],
    [1, "I"],
  ];
  let n = value;
  let out = "";

  for (const [amount, numeral] of pairs) {
    while (n >= amount) {
      out += numeral;
      n -= amount;
    }
  }

  return out || String(value);
}

const styles = StyleSheet.create({
  ankyAvatar: {
    borderColor: "rgba(216,176,107,0.55)",
    borderRadius: sojournMapTokens.card.avatar / 2,
    borderWidth: 1,
    height: sojournMapTokens.card.avatar,
    marginRight: sojournMapTokens.spacing.md,
    width: sojournMapTokens.card.avatar,
  },
  ankyCard: {
    alignItems: "center",
    backgroundColor: sojournMapTokens.colors.panelSoft,
    borderColor: sojournMapTokens.colors.panelBorder,
    borderRadius: sojournMapTokens.radius.md,
    borderWidth: 1,
    flexDirection: "row",
    marginBottom: sojournMapTokens.spacing.sm,
    minHeight: sojournMapTokens.card.minHeight,
    padding: sojournMapTokens.spacing.md,
  },
  ankyCardPressed: {
    opacity: 0.76,
  },
  ankyCount: {
    fontFamily: SERIF,
    fontSize: 17,
    fontWeight: "700",
    lineHeight: 21,
    textShadowColor: "rgba(0,0,0,0.45)",
    textShadowRadius: 3,
  },
  ankySection: {
    marginTop: sojournMapTokens.spacing.xs,
  },
  fragmentCount: {
    fontFamily: SERIF,
    fontSize: 22,
    fontWeight: "700",
    lineHeight: 22,
    opacity: 0.58,
  },
  fragmentMeta: {
    color: sojournMapTokens.colors.textMuted,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.caption,
    lineHeight: 17,
  },
  fragmentOpenGlyph: {
    color: sojournMapTokens.colors.gold,
    fontSize: 24,
    lineHeight: 28,
    marginLeft: sojournMapTokens.spacing.md,
  },
  fragmentPreview: {
    color: sojournMapTokens.colors.textSecondary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.body,
    lineHeight: 18,
  },
  fragmentRow: {
    alignItems: "center",
    backgroundColor: "rgba(9, 8, 22, 0.46)",
    borderColor: "rgba(216, 176, 107, 0.18)",
    borderRadius: sojournMapTokens.radius.md,
    borderWidth: 1,
    flexDirection: "row",
    marginBottom: 5,
    minHeight: 54,
    paddingHorizontal: sojournMapTokens.spacing.lg,
    paddingVertical: sojournMapTokens.spacing.xs,
  },
  fragmentSection: {
    marginTop: sojournMapTokens.spacing.sm,
  },
  fragmentTextBlock: {
    flex: 1,
    minWidth: 0,
  },
  ankyMeta: {
    color: sojournMapTokens.colors.textSecondary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.caption,
    marginTop: 2,
  },
  ankyPreview: {
    color: sojournMapTokens.colors.textMuted,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.body,
    marginTop: 4,
  },
  ankyTextBlock: {
    flex: 1,
    minWidth: 0,
  },
  ankyTitle: {
    color: sojournMapTokens.colors.textPrimary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.cardTitle,
    lineHeight: 23,
  },
  background: {
    flex: 1,
  },
  centerLine: {
    backgroundColor: sojournMapTokens.colors.track,
    bottom: 0,
    left: "50%",
    marginLeft: -1,
    position: "absolute",
    top: 0,
    width: 2,
  },
  container: {
    backgroundColor: "rgba(3, 3, 10, 0.18)",
    flex: 1,
  },
  dayNode: {
    alignItems: "center",
    borderRadius: sojournMapTokens.radius.pill,
    borderWidth: 2,
    elevation: 7,
    justifyContent: "center",
    shadowOffset: { height: 0, width: 0 },
  },
  dayNodeText: {
    color: sojournMapTokens.colors.textPrimary,
    fontFamily: SERIF,
    fontSize: 22,
    lineHeight: 27,
  },
  dayNodeTextSelected: {
    color: sojournMapTokens.colors.goldBright,
    fontSize: 28,
    lineHeight: 34,
  },
  dayRow: {
    alignItems: "center",
    flexDirection: "row",
    height: sojournMapTokens.dayNode.rowHeight,
    justifyContent: "center",
    width: "100%",
  },
  dayRowRightSpacer: {
    width: 94,
  },
  dayList: {
    flexShrink: 1,
    maxHeight: 336,
  },
  dayListContent: {
    paddingBottom: sojournMapTokens.spacing.xs,
  },
  dotRail: {
    alignItems: "center",
    flexDirection: "row",
    justifyContent: "flex-end",
    paddingRight: sojournMapTokens.spacing.lg,
    width: 94,
  },
  emptyCopy: {
    color: sojournMapTokens.colors.textMuted,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.body,
    lineHeight: 20,
    marginTop: sojournMapTokens.spacing.xs,
    textTransform: "lowercase",
  },
  emptyState: {
    backgroundColor: sojournMapTokens.colors.panelSoft,
    borderColor: sojournMapTokens.colors.panelBorder,
    borderRadius: sojournMapTokens.radius.md,
    borderWidth: 1,
    padding: sojournMapTokens.spacing.lg,
  },
  emptyTitle: {
    color: sojournMapTokens.colors.textPrimary,
    fontFamily: SERIF,
    fontSize: 16,
    lineHeight: 21,
    textTransform: "lowercase",
  },
  futureDay: {
    opacity: 0.48,
  },
  header: {
    alignItems: "center",
    paddingBottom: sojournMapTokens.spacing.md,
    paddingHorizontal: sojournMapTokens.spacing.xl,
    paddingTop: sojournMapTokens.spacing.xxxl,
  },
  headerDiamond: {
    borderColor: sojournMapTokens.colors.gold,
    borderWidth: 1,
    height: 9,
    marginHorizontal: 10,
    transform: [{ rotate: "45deg" }],
    width: 9,
  },
  headerLine: {
    backgroundColor: sojournMapTokens.colors.trackGold,
    height: 1,
    width: 78,
  },
  headerOrnament: {
    alignItems: "center",
    flexDirection: "row",
    marginTop: sojournMapTokens.spacing.sm,
  },
  mapArea: {
    flex: 1,
    position: "relative",
  },
  mapTodayButton: {
    alignItems: "center",
    backgroundColor: "rgba(5, 5, 14, 0.82)",
    borderColor: "rgba(216, 176, 107, 0.52)",
    borderRadius: sojournMapTokens.radius.pill,
    borderWidth: 1,
    bottom: sojournMapTokens.spacing.md,
    minHeight: 36,
    minWidth: 132,
    paddingHorizontal: sojournMapTokens.spacing.lg,
    position: "absolute",
    right: sojournMapTokens.spacing.lg,
    justifyContent: "center",
    zIndex: 4,
  },
  mapTodayButtonText: {
    color: sojournMapTokens.colors.goldBright,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.caption,
    fontWeight: "700",
    lineHeight: 17,
    textTransform: "lowercase",
  },
  openGlyph: {
    color: sojournMapTokens.colors.gold,
    fontSize: 26,
    marginLeft: sojournMapTokens.spacing.md,
  },
  panel: {
    backgroundColor: sojournMapTokens.colors.panel,
    paddingHorizontal: sojournMapTokens.spacing.lg,
    paddingTop: sojournMapTokens.spacing.md,
  },
  panelSubtitle: {
    color: sojournMapTokens.colors.textSecondary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.subtitle,
    marginBottom: sojournMapTokens.spacing.md,
    marginTop: 2,
    textAlign: "center",
    textTransform: "lowercase",
  },
  panelSummary: {
    color: sojournMapTokens.colors.goldBright,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.subtitle,
    lineHeight: 22,
    marginBottom: sojournMapTokens.spacing.xs,
    marginTop: 2,
    textAlign: "center",
  },
  panelTitle: {
    color: sojournMapTokens.colors.textPrimary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.sheetTitle,
    lineHeight: 36,
    textAlign: "center",
  },
  panelTopLine: {
    alignSelf: "stretch",
    backgroundColor: "rgba(244, 241, 234, 0.72)",
    height: StyleSheet.hairlineWidth,
    marginBottom: sojournMapTokens.spacing.sm,
    marginHorizontal: -sojournMapTokens.spacing.lg,
  },
  pressed: {
    opacity: 0.72,
  },
  sectionDivider: {
    alignItems: "center",
    flexDirection: "row",
    gap: sojournMapTokens.spacing.md,
    marginBottom: sojournMapTokens.spacing.sm,
    marginTop: sojournMapTokens.spacing.xs,
  },
  sectionLine: {
    backgroundColor: sojournMapTokens.colors.trackGold,
    flex: 1,
    height: 1,
  },
  sectionTitle: {
    color: sojournMapTokens.colors.goldBright,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.subtitle,
    fontWeight: "700",
    lineHeight: 22,
    textTransform: "lowercase",
  },
  secondarySubtitle: {
    color: sojournMapTokens.colors.textMuted,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.caption,
    lineHeight: 17,
    marginTop: 4,
  },
  scrollContent: {
    alignItems: "center",
    paddingBottom: 190,
    paddingTop: sojournMapTokens.spacing.sm,
  },
  subtitle: {
    color: sojournMapTokens.colors.textSecondary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.subtitle,
    lineHeight: 22,
    marginTop: 2,
  },
  title: {
    color: sojournMapTokens.colors.textPrimary,
    fontFamily: SERIF,
    fontSize: sojournMapTokens.typography.title,
    lineHeight: 42,
    textShadowColor: "rgba(216,176,107,0.25)",
    textShadowOffset: { height: 0, width: 0 },
    textShadowRadius: 12,
  },
});
