import { useEffect, useRef, useState } from "react";
import { getReminderState, logBreak, logWater, pauseAll, resumeAll, snoozeReminder } from "../services/reminderApi";
import { getSettings } from "../services/settingsApi";
import { getTodayStats } from "../services/statsApi";
import type { LogSource } from "../types/log";
import type { ReminderStateDto, ReminderType } from "../types/reminder";
import type { SettingsDto } from "../types/settings";
import type { TodayStatsDto } from "../types/stats";
import { pageLayouts, pageStyles } from "./pageClassNames";
import { PageBanner, PageButton, PageChip, PageMetricCard, PageSection } from "./pageHeroUi";

type DashboardFeedback = {
  tone: "success" | "error";
  message: string;
};

type DashboardPageProps = {
  isActive?: boolean;
  shouldWarmLoad?: boolean;
  onInitialLoadSettled?: () => void;
};

type ReminderStatusKind = "normal" | "quiet" | "paused" | "snoozed" | "due" | "disabled";

type ReminderStatusViewModel = {
  kind: ReminderStatusKind;
  label: string;
  detail: string;
  countdownText: string;
};

const DASHBOARD_SOURCE: LogSource = "manual";
const DASHBOARD_POLL_INTERVAL_MS = 15_000;
const REMINDER_TYPES: ReminderType[] = ["water", "break"];

const REMINDER_LABELS: Record<ReminderType, string> = {
  water: "喝水提醒",
  break: "起身提醒",
};

const REMINDER_ACTION_LABELS: Record<ReminderType, string> = {
  water: "喝水",
  break: "起身",
};

function createEmptySettings(): SettingsDto {
  return {
    waterIntervalMinutes: 45,
    breakIntervalMinutes: 60,
    waterEnabled: true,
    breakEnabled: true,
    quietHoursEnabled: false,
    quietStartTime: "22:30",
    quietEndTime: "08:00",
    idlePauseEnabled: false,
    idleThresholdMinutes: 10,
    autoStartEnabled: false,
    reminderSoundEnabled: true,
    createdAt: "",
    updatedAt: "",
  };
}

function createEmptyTodayStats(): TodayStatsDto {
  return {
    waterCompletedCount: 0,
    breakCompletedCount: 0,
    totalCompletedCount: 0,
    snoozedCount: 0,
    averageResponseSeconds: null,
  };
}

function getErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function mapReminderStates(reminderStates: ReminderStateDto[]) {
  const mapped: Record<ReminderType, ReminderStateDto | null> = {
    water: null,
    break: null,
  };

  for (const reminderState of reminderStates) {
    mapped[reminderState.type] = reminderState;
  }

  return mapped;
}

function getLatestPausedUntil(reminderStates: ReminderStateDto[]) {
  return reminderStates.reduce<string | null>((latestPausedUntil, reminderState) => {
    if (!reminderState.isPaused || !reminderState.pausedUntil) {
      return latestPausedUntil;
    }

    if (!latestPausedUntil || reminderState.pausedUntil > latestPausedUntil) {
      return reminderState.pausedUntil;
    }

    return latestPausedUntil;
  }, null);
}

function mergeReminderStates(currentReminderStates: ReminderStateDto[], updates: ReminderStateDto[]) {
  const reminderStateMap = new Map<ReminderType, ReminderStateDto>();

  for (const reminderState of currentReminderStates) {
    reminderStateMap.set(reminderState.type, reminderState);
  }

  for (const reminderState of updates) {
    reminderStateMap.set(reminderState.type, reminderState);
  }

  return REMINDER_TYPES.flatMap((reminderType) => {
    const reminderState = reminderStateMap.get(reminderType);
    return reminderState ? [reminderState] : [];
  });
}

function incrementCompletedStats(currentStats: TodayStatsDto, reminderType: ReminderType): TodayStatsDto {
  return {
    ...currentStats,
    waterCompletedCount: currentStats.waterCompletedCount + (reminderType === "water" ? 1 : 0),
    breakCompletedCount: currentStats.breakCompletedCount + (reminderType === "break" ? 1 : 0),
    totalCompletedCount: currentStats.totalCompletedCount + 1,
  };
}

function incrementSnoozedStats(currentStats: TodayStatsDto): TodayStatsDto {
  return {
    ...currentStats,
    snoozedCount: currentStats.snoozedCount + 1,
  };
}

function isReminderEnabled(settings: SettingsDto, reminderType: ReminderType) {
  return reminderType === "water" ? settings.waterEnabled : settings.breakEnabled;
}

function parseClockMinutes(value: string) {
  const [hours, minutes] = value.split(":").map(Number);
  return hours * 60 + minutes;
}

function isQuietHoursActive(settings: SettingsDto, now: Date) {
  if (!settings.quietHoursEnabled || settings.quietStartTime === settings.quietEndTime) {
    return false;
  }

  const currentMinutes = now.getHours() * 60 + now.getMinutes();
  const startMinutes = parseClockMinutes(settings.quietStartTime);
  const endMinutes = parseClockMinutes(settings.quietEndTime);

  if (startMinutes < endMinutes) {
    return currentMinutes >= startMinutes && currentMinutes < endMinutes;
  }

  return currentMinutes >= startMinutes || currentMinutes < endMinutes;
}

function isPauseActive(reminderState: ReminderStateDto | null, nowIso: string) {
  if (!reminderState?.isPaused) {
    return false;
  }

  return !reminderState.pausedUntil || reminderState.pausedUntil > nowIso;
}

function isSnoozeActive(reminderState: ReminderStateDto | null, nowIso: string) {
  return Boolean(reminderState?.snoozeUntil && reminderState.snoozeUntil > nowIso);
}

function hasTriggeredCurrentCycle(reminderState: ReminderStateDto | null) {
  if (!reminderState?.nextDueAt || !reminderState.lastRemindedAt) {
    return false;
  }

  return reminderState.lastRemindedAt >= reminderState.nextDueAt;
}

function formatClockTime(timestamp: string | null) {
  if (!timestamp) {
    return "--";
  }

  return new Date(timestamp).toLocaleTimeString("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function formatRefreshTime(timestamp: string | null) {
  if (!timestamp) {
    return "--";
  }

  return new Date(timestamp).toLocaleTimeString("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

function formatRelativeTime(target: string | null, now: Date) {
  if (!target) {
    return "--";
  }

  const targetTime = new Date(target).getTime();
  if (Number.isNaN(targetTime)) {
    return "--";
  }

  const diffMinutes = Math.ceil((targetTime - now.getTime()) / 60_000);

  if (diffMinutes <= 0) {
    return "现在";
  }

  if (diffMinutes < 60) {
    return `${diffMinutes} 分钟后`;
  }

  const hours = Math.floor(diffMinutes / 60);
  const minutes = diffMinutes % 60;

  if (hours < 24) {
    return minutes === 0 ? `${hours} 小时后` : `${hours} 小时 ${minutes} 分钟后`;
  }

  const days = Math.floor(hours / 24);
  const remainingHours = hours % 24;

  if (remainingHours === 0 && minutes === 0) {
    return `${days} 天后`;
  }

  if (remainingHours === 0) {
    return `${days} 天 ${minutes} 分钟后`;
  }

  return `${days} 天 ${remainingHours} 小时后`;
}

function isSameLocalCalendarDay(timestamp: string | null, now: Date) {
  if (!timestamp) {
    return false;
  }

  const completedAt = new Date(timestamp);
  if (Number.isNaN(completedAt.getTime())) {
    return false;
  }

  return (
    completedAt.getFullYear() === now.getFullYear() &&
    completedAt.getMonth() === now.getMonth() &&
    completedAt.getDate() === now.getDate()
  );
}

function formatLastCompleted(reminderState: ReminderStateDto | null, completedCount: number, now: Date) {
  const lastCompletedAt = reminderState?.lastCompletedAt ?? null;

  if (completedCount === 0 || !isSameLocalCalendarDay(lastCompletedAt, now)) {
    return "今天还没有记录";
  }

  return `上次完成 ${formatClockTime(lastCompletedAt)}`;
}

function getReminderChipTone(kind: ReminderStatusKind) {
  switch (kind) {
    case "normal":
      return "success";
    case "quiet":
      return "warning";
    case "paused":
    case "snoozed":
      return "primary";
    case "due":
      return "danger";
    case "disabled":
    default:
      return "default";
  }
}

function buildReminderStatus(
  reminderType: ReminderType,
  reminderState: ReminderStateDto | null,
  settings: SettingsDto,
  now: Date,
): ReminderStatusViewModel {
  const nowIso = now.toISOString();
  const enabled = isReminderEnabled(settings, reminderType);

  if (!enabled) {
    return {
      kind: "disabled",
      label: "已关闭",
      detail: "该提醒已在设置页关闭。",
      countdownText: "已关闭",
    };
  }

  if (!reminderState) {
    return {
      kind: "disabled",
      label: "未就绪",
      detail: "提醒状态尚未初始化。",
      countdownText: "--",
    };
  }

  if (isPauseActive(reminderState, nowIso)) {
    return {
      kind: "paused",
      label: "暂停中",
      detail: reminderState.pausedUntil
        ? `全局暂停至 ${formatClockTime(reminderState.pausedUntil)}`
        : "已暂停，等待手动恢复。",
      countdownText: reminderState.pausedUntil ? formatRelativeTime(reminderState.pausedUntil, now) : "已暂停",
    };
  }

  if (isQuietHoursActive(settings, now)) {
    return {
      kind: "quiet",
      label: "静默中",
      detail: reminderState.nextDueAt
        ? `静默时段至 ${settings.quietEndTime}，原计划 ${formatClockTime(reminderState.nextDueAt)}`
        : `静默时段至 ${settings.quietEndTime}`,
      countdownText: "静默中",
    };
  }

  if (isSnoozeActive(reminderState, nowIso)) {
    return {
      kind: "snoozed",
      label: "稍后提醒",
      detail: `已延后至 ${formatClockTime(reminderState.snoozeUntil)}`,
      countdownText: formatRelativeTime(reminderState.snoozeUntil, now),
    };
  }

  if (reminderState.nextDueAt && reminderState.nextDueAt <= nowIso) {
    return {
      kind: "due",
      label: "待处理",
      detail: hasTriggeredCurrentCycle(reminderState)
        ? "提醒已触发，等待完成或稍后处理。"
        : "已到提醒时间，等待下一次调度检查。",
      countdownText: "现在",
    };
  }

  return {
    kind: "normal",
    label: "正常",
    detail: reminderState.nextDueAt
      ? `下一次预计 ${formatClockTime(reminderState.nextDueAt)}`
      : "等待下一次提醒时间。",
    countdownText: formatRelativeTime(reminderState.nextDueAt, now),
  };
}

function pickSnoozeTarget(
  settings: SettingsDto,
  reminderStates: Record<ReminderType, ReminderStateDto | null>,
  now: Date,
) {
  const nowIso = now.toISOString();

  if (REMINDER_TYPES.some((reminderType) => isPauseActive(reminderStates[reminderType], nowIso))) {
    return null;
  }

  const candidates = REMINDER_TYPES.filter((reminderType) => {
    const reminderState = reminderStates[reminderType];
    return isReminderEnabled(settings, reminderType) && reminderState;
  }).map((reminderType) => reminderStates[reminderType] as ReminderStateDto);

  if (candidates.length === 0) {
    return null;
  }

  const sortedCandidates = [...candidates].sort((left, right) => {
    const leftTime = left.nextDueAt ? new Date(left.nextDueAt).getTime() : Number.POSITIVE_INFINITY;
    const rightTime = right.nextDueAt ? new Date(right.nextDueAt).getTime() : Number.POSITIVE_INFINITY;
    return leftTime - rightTime;
  });

  return sortedCandidates[0]?.type ?? null;
}

export default function DashboardPage({
  isActive = true,
  shouldWarmLoad = false,
  onInitialLoadSettled,
}: DashboardPageProps) {
  const [settings, setSettings] = useState<SettingsDto>(createEmptySettings);
  const [todayStats, setTodayStats] = useState<TodayStatsDto>(createEmptyTodayStats);
  const [reminderStates, setReminderStates] = useState<ReminderStateDto[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [activeAction, setActiveAction] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<DashboardFeedback | null>(null);
  const [lastRefreshedAt, setLastRefreshedAt] = useState<string | null>(null);
  const [now, setNow] = useState(() => new Date());
  const hasLoadedOnceRef = useRef(false);
  const hasReportedInitialLoadSettledRef = useRef(false);
  const isInitialLoadInFlightRef = useRef(false);
  const wasActiveRef = useRef(false);
  const mutationVersionRef = useRef(0);

  async function loadDashboardData(options?: {
    showLoading?: boolean;
    showRefreshing?: boolean;
    showFeedbackOnError?: boolean;
    isInitialLoad?: boolean;
  }) {
    const showLoading = options?.showLoading ?? false;
    const showRefreshing = options?.showRefreshing ?? false;
    const showFeedbackOnError = options?.showFeedbackOnError ?? true;
    const isInitialLoad = options?.isInitialLoad ?? false;
    const mutationVersion = mutationVersionRef.current;

    if (isInitialLoad) {
      isInitialLoadInFlightRef.current = true;
    }

    if (showLoading) {
      setIsLoading(true);
    }

    if (showRefreshing) {
      setIsRefreshing(true);
    }

    try {
      const [nextSettings, nextReminderStates, nextTodayStats] = await Promise.all([
        getSettings(),
        getReminderState(),
        getTodayStats(),
      ]);

      if (mutationVersion !== mutationVersionRef.current) {
        return false;
      }

      setSettings(nextSettings);
      setReminderStates(nextReminderStates);
      setTodayStats(nextTodayStats);
      setLastRefreshedAt(new Date().toISOString());
      setFeedback(null);
      hasLoadedOnceRef.current = true;
      return true;
    } catch (error) {
      if (mutationVersion !== mutationVersionRef.current) {
        return false;
      }

      if (showFeedbackOnError) {
        setFeedback({
          tone: "error",
          message: `读取 Dashboard 数据失败：${getErrorMessage(error)}`,
        });
      }

      return false;
    } finally {
      if (showLoading) {
        setIsLoading(false);
      }

      if (showRefreshing) {
        setIsRefreshing(false);
      }

      if (isInitialLoad) {
        isInitialLoadInFlightRef.current = false;

        if (!hasReportedInitialLoadSettledRef.current) {
          hasReportedInitialLoadSettledRef.current = true;
          onInitialLoadSettled?.();
        }

        if (!hasLoadedOnceRef.current && isActive && !showFeedbackOnError) {
          void loadDashboardData({ showLoading: true });
        }
      }
    }
  }

  async function refreshTodayStatsSilently() {
    const mutationVersion = mutationVersionRef.current;

    try {
      const nextTodayStats = await getTodayStats();

      if (mutationVersion !== mutationVersionRef.current) {
        return;
      }

      setTodayStats(nextTodayStats);
      setLastRefreshedAt(new Date().toISOString());
    } catch {
      // 后续轮询会继续收敛，这里不覆盖当前成功反馈。
    }
  }

  function applyLocalReminderSync(nextReminderStates: ReminderStateDto[]) {
    mutationVersionRef.current += 1;
    setReminderStates((currentReminderStates) => mergeReminderStates(currentReminderStates, nextReminderStates));
    setLastRefreshedAt(new Date().toISOString());
  }

  useEffect(() => {
    if (!isActive) {
      wasActiveRef.current = false;
      return;
    }

    if (wasActiveRef.current) {
      return;
    }

    wasActiveRef.current = true;

    if (!hasLoadedOnceRef.current) {
      if (isInitialLoadInFlightRef.current) {
        return;
      }

      void loadDashboardData({ showLoading: true, isInitialLoad: true });
      return;
    }

    void loadDashboardData({ showFeedbackOnError: false });
  }, [isActive]);

  useEffect(() => {
    if (!shouldWarmLoad || isActive || hasLoadedOnceRef.current || isInitialLoadInFlightRef.current) {
      return;
    }

    void loadDashboardData({
      showLoading: true,
      showFeedbackOnError: false,
      isInitialLoad: true,
    });
  }, [isActive, shouldWarmLoad]);

  useEffect(() => {
    if (!isActive) {
      return;
    }

    setNow(new Date());

    const timerId = window.setInterval(() => {
      setNow(new Date());
    }, 1000);

    return () => {
      window.clearInterval(timerId);
    };
  }, [isActive]);

  useEffect(() => {
    if (!isActive) {
      return;
    }

    const timerId = window.setInterval(() => {
      if (activeAction) {
        return;
      }

      void loadDashboardData({ showFeedbackOnError: false });
    }, DASHBOARD_POLL_INTERVAL_MS);

    return () => {
      window.clearInterval(timerId);
    };
  }, [activeAction, isActive]);

  const reminderStatesByType = mapReminderStates(reminderStates);
  const waterState = reminderStatesByType.water;
  const breakState = reminderStatesByType.break;
  const waterStatus = buildReminderStatus("water", waterState, settings, now);
  const breakStatus = buildReminderStatus("break", breakState, settings, now);
  const snoozeTarget = pickSnoozeTarget(settings, reminderStatesByType, now);
  const anyReminderPaused = REMINDER_TYPES.some((reminderType) =>
    isPauseActive(reminderStatesByType[reminderType], now.toISOString()),
  );
  const isBusy = isRefreshing || activeAction !== null;
  const pauseActionLabel = anyReminderPaused ? "再加 30 分钟" : "暂停 30 分钟";

  async function handleLogWater() {
    setActiveAction("记录喝水");
    setFeedback(null);

    try {
      const nextReminderState = await logWater(DASHBOARD_SOURCE);
      applyLocalReminderSync([nextReminderState]);
      setTodayStats((currentStats) => incrementCompletedStats(currentStats, "water"));
      setFeedback({ tone: "success", message: "已记录一次喝水。" });
      void refreshTodayStatsSilently();
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `记录喝水失败：${getErrorMessage(error)}`,
      });
    } finally {
      setActiveAction(null);
    }
  }

  async function handleLogBreak() {
    setActiveAction("记录起身");
    setFeedback(null);

    try {
      const nextReminderState = await logBreak(DASHBOARD_SOURCE);
      applyLocalReminderSync([nextReminderState]);
      setTodayStats((currentStats) => incrementCompletedStats(currentStats, "break"));
      setFeedback({ tone: "success", message: "已记录一次起身。" });
      void refreshTodayStatsSilently();
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `记录起身失败：${getErrorMessage(error)}`,
      });
    } finally {
      setActiveAction(null);
    }
  }

  async function handleSnooze() {
    if (!snoozeTarget) {
      return;
    }

    const currentSnoozeTarget = snoozeTarget;

    setActiveAction("稍后 10 分钟");
    setFeedback(null);

    try {
      const nextReminderState = await snoozeReminder(currentSnoozeTarget, 10, DASHBOARD_SOURCE);
      applyLocalReminderSync([nextReminderState]);
      setTodayStats((currentStats) => incrementSnoozedStats(currentStats));
      setFeedback({
        tone: "success",
        message: `${REMINDER_ACTION_LABELS[currentSnoozeTarget]}提醒已延后 10 分钟。`,
      });
      void refreshTodayStatsSilently();
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `稍后 10 分钟失败：${getErrorMessage(error)}`,
      });
    } finally {
      setActiveAction(null);
    }
  }

  async function handlePause() {
    const isExtendingPause = anyReminderPaused;
    const nextActionName = isExtendingPause ? "再加 30 分钟" : "暂停 30 分钟";

    setActiveAction(nextActionName);
    setFeedback(null);

    try {
      const nextReminderStates = await pauseAll(30);
      const nextPausedUntil = getLatestPausedUntil(nextReminderStates);
      applyLocalReminderSync(nextReminderStates);
      setFeedback({
        tone: "success",
        message: isExtendingPause
          ? nextPausedUntil
            ? `已为全部提醒追加 30 分钟，当前暂停至 ${formatClockTime(nextPausedUntil)}。`
            : "已为全部提醒追加 30 分钟。"
          : nextPausedUntil
            ? `已暂停全部提醒至 ${formatClockTime(nextPausedUntil)}。`
            : "已暂停全部提醒 30 分钟。",
      });
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `${nextActionName}失败：${getErrorMessage(error)}`,
      });
    } finally {
      setActiveAction(null);
    }
  }

  async function handleResume() {
    setActiveAction("恢复提醒");
    setFeedback(null);

    try {
      const nextReminderStates = await resumeAll();
      applyLocalReminderSync(nextReminderStates);
      setFeedback({
        tone: "success",
        message: "已恢复提醒调度。",
      });
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `恢复提醒失败：${getErrorMessage(error)}`,
      });
    } finally {
      setActiveAction(null);
    }
  }

  if (isLoading) {
    return (
      <div className={pageLayouts.page}>
        <PageSection
          title="正在加载 Dashboard"
          description="正在读取设置、提醒状态与今日统计。"
          badge={<PageChip>加载中</PageChip>}
        >
          <p className={pageStyles.muted}>首次进入时会并行同步主界面所需的关键数据。</p>
        </PageSection>
      </div>
    );
  }

  return (
    <div className={pageLayouts.page}>
      {feedback ? <PageBanner tone={feedback.tone}>{feedback.message}</PageBanner> : null}

      <section className={pageLayouts.metricGrid}>
        <PageMetricCard
          title="今日喝水次数"
          badge={<PageChip>今日</PageChip>}
          value={`${todayStats.waterCompletedCount} 次`}
          description={formatLastCompleted(waterState, todayStats.waterCompletedCount, now)}
        />
        <PageMetricCard
          title="今日起身次数"
          badge={<PageChip>今日</PageChip>}
          value={`${todayStats.breakCompletedCount} 次`}
          description={formatLastCompleted(breakState, todayStats.breakCompletedCount, now)}
        />
        <PageMetricCard
          title="下次喝水提醒"
          badge={<PageChip tone={getReminderChipTone(waterStatus.kind)}>{waterStatus.label}</PageChip>}
          value={waterStatus.countdownText}
          description={waterStatus.detail}
        />
        <PageMetricCard
          title="下次起身提醒"
          badge={<PageChip tone={getReminderChipTone(breakStatus.kind)}>{breakStatus.label}</PageChip>}
          value={breakStatus.countdownText}
          description={breakStatus.detail}
        />
      </section>

      <section className={pageLayouts.twoColumnGrid}>
        <PageSection
          title="快捷动作"
          description="支持手动记录、稍后提醒、全局暂停与手动刷新。"
          action={
            <PageButton
              type="button"
              tone="headerGhost"
              onClick={() => {
                void loadDashboardData({ showRefreshing: true });
              }}
              isDisabled={isBusy}
              isLoading={isRefreshing}
            >
              手动刷新
            </PageButton>
          }
        >
          <div className={pageLayouts.actionGrid}>
            <PageButton
              type="button"
              tone="primary"
              onClick={() => {
                void handleLogWater();
              }}
              isDisabled={isBusy}
              isLoading={activeAction === "记录喝水"}
            >
              我刚喝水了
            </PageButton>
            <PageButton
              type="button"
              tone="primary"
              onClick={() => {
                void handleLogBreak();
              }}
              isDisabled={isBusy}
              isLoading={activeAction === "记录起身"}
            >
              我刚起身了
            </PageButton>
            <PageButton
              type="button"
              tone="secondary"
              onClick={() => {
                void handleSnooze();
              }}
              isDisabled={isBusy || !snoozeTarget}
              isLoading={activeAction === "稍后 10 分钟"}
            >
              稍后 10 分钟
            </PageButton>
            <PageButton
              type="button"
              tone="secondary"
              onClick={() => {
                void handlePause();
              }}
              isDisabled={isBusy}
              isLoading={activeAction === "暂停 30 分钟" || activeAction === "再加 30 分钟"}
            >
              {pauseActionLabel}
            </PageButton>
            {anyReminderPaused ? (
              <PageButton
                type="button"
                tone="ghost"
                className="sm:col-span-2"
                onClick={() => {
                  void handleResume();
                }}
                isDisabled={isBusy}
                isLoading={activeAction === "恢复提醒"}
              >
                恢复提醒
              </PageButton>
            ) : null}
          </div>

          <p className={pageStyles.muted}>
            {snoozeTarget
              ? `“稍后 10 分钟”将作用于${REMINDER_ACTION_LABELS[snoozeTarget]}提醒。`
              : "当前没有可延后的提醒，或提醒已处于全局暂停状态。"} 测试提醒已移至设置页，可在调整声音后单独验证提醒窗口与提示音。
          </p>
        </PageSection>

        <PageSection
          title="提醒状态"
          description="显示每类提醒的当前标签、节奏与下一次时间点。"
          badge={<PageChip tone="primary">实时倒计时</PageChip>}
        >
          <div className={pageLayouts.simpleList}>
            {REMINDER_TYPES.map((reminderType) => {
              const reminderState = reminderStatesByType[reminderType];
              const status = reminderType === "water" ? waterStatus : breakStatus;

              return (
                <div key={reminderType} className={pageStyles.statusRow}>
                  <div className="space-y-1.5">
                    <p className={pageStyles.label}>{REMINDER_LABELS[reminderType]}</p>
                    <p className={pageStyles.muted}>{status.detail}</p>
                    <p className={pageStyles.subtle}>
                      {reminderState?.nextDueAt ? `计划时间 ${formatClockTime(reminderState.nextDueAt)}` : "暂未计算下次提醒"}
                    </p>
                  </div>
                  <PageChip tone={getReminderChipTone(status.kind)}>{status.label}</PageChip>
                </div>
              );
            })}
          </div>
        </PageSection>
      </section>

      <PageSection
        title="今日概览"
        description="汇总今日完成次数、静默时段与空闲暂停设置，便于快速确认当前提醒策略。"
        badge={<PageChip>更新于 {formatRefreshTime(lastRefreshedAt)}</PageChip>}
      >
        <p className={pageStyles.muted}>
          今日共完成 {todayStats.totalCompletedCount} 次，snooze {todayStats.snoozedCount} 次。
          {settings.quietHoursEnabled
            ? ` 静默时段 ${settings.quietStartTime} - ${settings.quietEndTime}。`
            : " 当前未开启静默时段。"}
          {settings.idlePauseEnabled
            ? ` 空闲 ${settings.idleThresholdMinutes} 分钟后会自动暂停提醒。`
            : " 当前未开启空闲暂停。"}
        </p>
      </PageSection>
    </div>
  );
}
