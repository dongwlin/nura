import { Progress } from "@heroui/react";
import { useEffect, useRef, useState } from "react";
import { getTodayStats, getWeekStats } from "../services/statsApi";
import type { TodayStatsDto, WeekStatsDto } from "../types/stats";
import { pageLayouts, pageStyles } from "./pageClassNames";
import { PageBanner, PageButton, PageChip, PageMetricCard, PageSection } from "./pageHeroUi";

type StatsFeedback = {
  tone: "success" | "error";
  message: string;
};

type StatsPageProps = {
  isActive?: boolean;
  shouldWarmLoad?: boolean;
  onInitialLoadSettled?: () => void;
};

const STATS_POLL_INTERVAL_MS = 15_000;

function createEmptyTodayStats(): TodayStatsDto {
  return {
    waterCompletedCount: 0,
    breakCompletedCount: 0,
    totalCompletedCount: 0,
    snoozedCount: 0,
    averageResponseSeconds: null,
  };
}

function createEmptyWeekStats(): WeekStatsDto {
  return {
    waterCompletedCount: 0,
    breakCompletedCount: 0,
    totalCompletedCount: 0,
    snoozedCount: 0,
    averageResponseSeconds: null,
    dailyTrend: [],
  };
}

function getErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function formatRefreshTime(timestamp: string | null) {
  if (!timestamp) {
    return "--";
  }

  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) {
    return "--";
  }

  return date.toLocaleTimeString("zh-CN", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function formatResponseTime(seconds: number | null) {
  if (seconds === null) {
    return "暂无数据";
  }

  if (seconds < 60) {
    return `${seconds} 秒`;
  }

  const totalMinutes = Math.floor(seconds / 60);
  const remainingSeconds = seconds % 60;

  if (totalMinutes < 60) {
    return remainingSeconds === 0 ? `${totalMinutes} 分钟` : `${totalMinutes} 分 ${remainingSeconds} 秒`;
  }

  const totalHours = Math.floor(totalMinutes / 60);
  const remainingMinutes = totalMinutes % 60;

  if (totalHours < 24) {
    if (remainingMinutes === 0) {
      return `${totalHours} 小时`;
    }

    return `${totalHours} 小时 ${remainingMinutes} 分钟`;
  }

  const days = Math.floor(totalHours / 24);
  const hours = totalHours % 24;

  if (hours === 0) {
    return `${days} 天`;
  }

  return `${days} 天 ${hours} 小时`;
}

function formatTrendDate(value: string) {
  if (!value) {
    return "--";
  }

  const date = new Date(`${value}T00:00:00`);
  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return date.toLocaleDateString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    weekday: "short",
  });
}

export default function StatsPage({
  isActive = true,
  shouldWarmLoad = false,
  onInitialLoadSettled,
}: StatsPageProps) {
  const [todayStats, setTodayStats] = useState<TodayStatsDto>(createEmptyTodayStats);
  const [weekStats, setWeekStats] = useState<WeekStatsDto>(createEmptyWeekStats);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [feedback, setFeedback] = useState<StatsFeedback | null>(null);
  const [lastRefreshedAt, setLastRefreshedAt] = useState<string | null>(null);
  const hasLoadedOnceRef = useRef(false);
  const hasReportedInitialLoadSettledRef = useRef(false);
  const isInitialLoadInFlightRef = useRef(false);
  const wasActiveRef = useRef(false);

  async function loadStatsData(options?: {
    showLoading?: boolean;
    showRefreshing?: boolean;
    showFeedbackOnError?: boolean;
    isInitialLoad?: boolean;
  }) {
    const showLoading = options?.showLoading ?? false;
    const showRefreshing = options?.showRefreshing ?? !showLoading;
    const showFeedbackOnError = options?.showFeedbackOnError ?? true;
    const isInitialLoad = options?.isInitialLoad ?? false;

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
      const [nextTodayStats, nextWeekStats] = await Promise.all([getTodayStats(), getWeekStats()]);

      setTodayStats(nextTodayStats);
      setWeekStats(nextWeekStats);
      setLastRefreshedAt(new Date().toISOString());
      setFeedback(null);
      hasLoadedOnceRef.current = true;
      return true;
    } catch (error) {
      if (showFeedbackOnError) {
        setFeedback({
          tone: "error",
          message: `读取 Stats 数据失败：${getErrorMessage(error)}`,
        });
      }
      return false;
    } finally {
      setIsLoading(false);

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
          void loadStatsData({ showLoading: true });
        }
      }
    }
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

      void loadStatsData({ showLoading: true, showRefreshing: false, isInitialLoad: true });
      return;
    }

    void loadStatsData({ showRefreshing: false, showFeedbackOnError: false });
  }, [isActive]);

  useEffect(() => {
    if (!shouldWarmLoad || isActive || hasLoadedOnceRef.current || isInitialLoadInFlightRef.current) {
      return;
    }

    void loadStatsData({
      showLoading: true,
      showRefreshing: false,
      showFeedbackOnError: false,
      isInitialLoad: true,
    });
  }, [isActive, shouldWarmLoad]);

  useEffect(() => {
    if (!isActive) {
      return;
    }

    const timerId = window.setInterval(() => {
      void loadStatsData({ showRefreshing: false, showFeedbackOnError: false });
    }, STATS_POLL_INTERVAL_MS);

    return () => {
      window.clearInterval(timerId);
    };
  }, [isActive]);

  const trendTotalCompleted = weekStats.dailyTrend.reduce((sum, point) => sum + point.totalCompletedCount, 0);
  const activeTrendDays = weekStats.dailyTrend.filter((point) => point.totalCompletedCount > 0).length;
  const maxTrendValue = Math.max(...weekStats.dailyTrend.map((point) => point.totalCompletedCount), 0);

  if (isLoading) {
    return (
      <div className={pageLayouts.page}>
        <PageSection
          title="正在加载 Stats"
          description="正在读取今日统计、本周统计与近 7 天趋势。"
          badge={<PageChip>加载中</PageChip>}
        >
          <p className={pageStyles.muted}>统计页会同步今日、周维度和趋势数据后再渲染。</p>
        </PageSection>
      </div>
    );
  }

  return (
    <div className={pageLayouts.page}>
      {feedback ? <PageBanner tone={feedback.tone}>{feedback.message}</PageBanner> : null}

      <PageSection
        title="统计概览"
        description="展示今日、本周与近 7 天的完成情况、snooze 次数和平均响应时间。"
        action={
          <PageButton
            type="button"
            tone="headerGhost"
            onClick={() => {
              void loadStatsData({ showRefreshing: true });
            }}
            isDisabled={isRefreshing}
            isLoading={isRefreshing}
          >
            手动刷新
          </PageButton>
        }
      >
        <p className={pageStyles.muted}>
          今日完成 {todayStats.totalCompletedCount} 次，本周完成 {weekStats.totalCompletedCount} 次，最近刷新于 {formatRefreshTime(lastRefreshedAt)}。
        </p>
      </PageSection>

      <section className={pageLayouts.metricGrid}>
        <PageMetricCard
          title="今日完成次数"
          badge={<PageChip>今日</PageChip>}
          value={`${todayStats.totalCompletedCount} 次`}
          description={`喝水 ${todayStats.waterCompletedCount} 次 · 起身 ${todayStats.breakCompletedCount} 次`}
        />
        <PageMetricCard
          title="本周完成次数"
          badge={<PageChip>本周</PageChip>}
          value={`${weekStats.totalCompletedCount} 次`}
          description={`喝水 ${weekStats.waterCompletedCount} 次 · 起身 ${weekStats.breakCompletedCount} 次`}
        />
        <PageMetricCard
          title="Snooze 次数"
          badge={<PageChip>本周</PageChip>}
          value={`${weekStats.snoozedCount} 次`}
          description={`今日 ${todayStats.snoozedCount} 次 · 本周 ${weekStats.snoozedCount} 次`}
        />
        <PageMetricCard
          title="平均响应时间"
          badge={<PageChip>本周</PageChip>}
          value={formatResponseTime(weekStats.averageResponseSeconds)}
          description={`今日平均 ${formatResponseTime(todayStats.averageResponseSeconds)}`}
        />
      </section>

      <section className={pageLayouts.twoColumnGrid}>
        <PageSection
          title="近 7 天趋势"
          description={`最近 7 天共完成 ${trendTotalCompleted} 次，活跃日 ${activeTrendDays} / ${weekStats.dailyTrend.length || 7} 天。`}
          badge={<PageChip tone="primary">近 7 天</PageChip>}
        >
          {weekStats.dailyTrend.length === 0 ? (
            <p className={pageStyles.muted}>暂无近 7 天趋势数据。</p>
          ) : (
            <ul className={pageLayouts.simpleList}>
              {weekStats.dailyTrend.map((point) => (
                <li key={point.date} className={pageStyles.itemSurface}>
                  <div className="mb-3 flex items-center justify-between gap-3">
                    <span className={pageStyles.label}>{formatTrendDate(point.date)}</span>
                    <span className={pageStyles.fieldValue}>{point.totalCompletedCount} 次</span>
                  </div>
                  <Progress
                    aria-label={`${formatTrendDate(point.date)} 完成次数`}
                    color="primary"
                    maxValue={Math.max(maxTrendValue, 1)}
                    size="sm"
                    value={point.totalCompletedCount}
                  />
                </li>
              ))}
            </ul>
          )}
        </PageSection>

        <PageSection
          title="统计拆分"
          description="把喝水、起身、snooze 与响应时间拆开查看，方便对照日志结果。"
          badge={<PageChip>拆分</PageChip>}
        >
          <div className={pageLayouts.simpleList}>
            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span className={pageStyles.label}>喝水完成</span>
                <span className={pageStyles.muted}>统计 completed/water 动作。</span>
              </div>
              <span className={pageStyles.fieldValue}>今日 {todayStats.waterCompletedCount} · 本周 {weekStats.waterCompletedCount}</span>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span className={pageStyles.label}>起身完成</span>
                <span className={pageStyles.muted}>统计 completed/break 动作。</span>
              </div>
              <span className={pageStyles.fieldValue}>今日 {todayStats.breakCompletedCount} · 本周 {weekStats.breakCompletedCount}</span>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span className={pageStyles.label}>Snooze</span>
                <span className={pageStyles.muted}>来自 activity_logs(action=snoozed)。</span>
              </div>
              <span className={pageStyles.fieldValue}>今日 {todayStats.snoozedCount} · 本周 {weekStats.snoozedCount}</span>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span className={pageStyles.label}>响应时间</span>
                <span className={pageStyles.muted}>由 reminder_history.triggered_at 与 action_taken_at 计算。</span>
              </div>
              <span className={pageStyles.fieldValue}>
                今日 {formatResponseTime(todayStats.averageResponseSeconds)} · 本周 {formatResponseTime(weekStats.averageResponseSeconds)}
              </span>
            </div>
          </div>
        </PageSection>
      </section>
    </div>
  );
}
