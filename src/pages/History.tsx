import { useEffect, useRef, useState } from "react";
import { getRecentLogs, getRecentReminders } from "../services/historyApi";
import type {
  ActivityLogDto,
  LogAction,
  LogSource,
  ReminderHistoryAction,
  ReminderHistoryDto,
  ReminderHistoryStatus,
} from "../types/log";
import type { ReminderType } from "../types/reminder";
import { pageLayouts, pageStyles } from "./pageClassNames";
import { PageBanner, PageButton, PageChip, PageSection } from "./pageHeroUi";

type HistoryFeedback = {
  tone: "success" | "error";
  message: string;
};

type HistoryPageProps = {
  isActive?: boolean;
  shouldWarmLoad?: boolean;
  onInitialLoadSettled?: () => void;
};

const HISTORY_PAGE_SIZE = 50;
const HISTORY_POLL_INTERVAL_MS = 15_000;

const REMINDER_TYPE_LABELS: Record<ReminderType, string> = {
  water: "喝水",
  break: "起身",
};

const LOG_ACTION_LABELS: Record<LogAction, string> = {
  completed: "已完成",
  snoozed: "已稍后提醒",
  skipped: "已跳过",
  auto_reset: "已自动重置",
};

const LOG_SOURCE_LABELS: Record<LogSource, string> = {
  manual: "主界面",
  tray: "托盘",
  notification: "通知",
  system: "系统",
  reminder_window: "提醒窗口",
};

const REMINDER_STATUS_LABELS: Record<ReminderHistoryStatus, string> = {
  shown: "已触发",
  acted: "已处理",
  expired: "已过期",
};

const REMINDER_ACTION_LABELS: Record<ReminderHistoryAction, string> = {
  completed: "已完成",
  snoozed: "已稍后提醒",
  ignored: "已忽略",
};

function getErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function parseTimestamp(value: string) {
  const timestamp = new Date(value).getTime();
  return Number.isNaN(timestamp) ? Number.NEGATIVE_INFINITY : timestamp;
}

function sortByTimestampDesc<T>(items: T[], selectTimestamp: (item: T) => string) {
  return [...items].sort((left, right) => parseTimestamp(selectTimestamp(right)) - parseTimestamp(selectTimestamp(left)));
}

function formatDateTime(timestamp: string | null) {
  if (!timestamp) {
    return "--";
  }

  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) {
    return "--";
  }

  return date.toLocaleString("zh-CN", {
    hour12: false,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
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

function getReminderHistorySummary(entry: ReminderHistoryDto) {
  if (entry.status === "shown") {
    return "提醒已触发，等待完成或稍后处理。";
  }

  if (entry.status === "expired") {
    return "该提醒在下一次同类提醒前未被处理，已标记为 expired。";
  }

  if (entry.actionTaken) {
    return `处理动作：${REMINDER_ACTION_LABELS[entry.actionTaken]}`;
  }

  return "提醒已处理。";
}

function ActivityLogList({ entries }: { entries: ActivityLogDto[] }) {
  if (entries.length === 0) {
    return <p className={pageStyles.muted}>还没有活动日志。</p>;
  }

  return (
    <ul className={pageLayouts.simpleList}>
      {entries.map((entry) => (
        <li key={entry.id} className={pageStyles.itemSurface}>
          <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <span className={pageStyles.label}>
              {REMINDER_TYPE_LABELS[entry.type]} · {LOG_ACTION_LABELS[entry.action]}
            </span>
            <PageChip>{formatDateTime(entry.occurredAt)}</PageChip>
          </div>

          <div className="mt-3 flex flex-col gap-1.5">
            <span className={pageStyles.muted}>来源：{LOG_SOURCE_LABELS[entry.source]}</span>
            {entry.relatedReminderId !== null ? <span className={pageStyles.muted}>关联提醒：#{entry.relatedReminderId}</span> : null}
            {entry.note ? <span className={pageStyles.muted}>备注：{entry.note}</span> : null}
          </div>
        </li>
      ))}
    </ul>
  );
}

function ReminderHistoryList({ entries }: { entries: ReminderHistoryDto[] }) {
  if (entries.length === 0) {
    return <p className={pageStyles.muted}>还没有提醒历史。</p>;
  }

  return (
    <ul className={pageLayouts.simpleList}>
      {entries.map((entry) => (
        <li key={entry.id} className={pageStyles.itemSurface}>
          <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <span className={pageStyles.label}>
              {REMINDER_TYPE_LABELS[entry.type]}提醒 · {REMINDER_STATUS_LABELS[entry.status]}
            </span>
            <PageChip>{formatDateTime(entry.triggeredAt)}</PageChip>
          </div>

          <div className="mt-3 flex flex-col gap-1.5">
            <span className={pageStyles.muted}>{getReminderHistorySummary(entry)}</span>
            {entry.actionTakenAt ? <span className={pageStyles.muted}>处理时间：{formatDateTime(entry.actionTakenAt)}</span> : null}
            <span className={pageStyles.muted}>记录 ID：#{entry.id}</span>
          </div>
        </li>
      ))}
    </ul>
  );
}

export default function HistoryPage({
  isActive = true,
  shouldWarmLoad = false,
  onInitialLoadSettled,
}: HistoryPageProps) {
  const [activityLogs, setActivityLogs] = useState<ActivityLogDto[]>([]);
  const [reminderHistory, setReminderHistory] = useState<ReminderHistoryDto[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [feedback, setFeedback] = useState<HistoryFeedback | null>(null);
  const [lastRefreshedAt, setLastRefreshedAt] = useState<string | null>(null);
  const hasLoadedOnceRef = useRef(false);
  const hasReportedInitialLoadSettledRef = useRef(false);
  const isInitialLoadInFlightRef = useRef(false);
  const wasActiveRef = useRef(false);

  async function loadHistoryData(options?: {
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
      const [nextActivityLogs, nextReminderHistory] = await Promise.all([
        getRecentLogs(HISTORY_PAGE_SIZE),
        getRecentReminders(HISTORY_PAGE_SIZE),
      ]);

      setActivityLogs(sortByTimestampDesc(nextActivityLogs, (entry) => entry.occurredAt));
      setReminderHistory(sortByTimestampDesc(nextReminderHistory, (entry) => entry.triggeredAt));
      setLastRefreshedAt(new Date().toISOString());
      setFeedback(null);
      hasLoadedOnceRef.current = true;
    } catch (error) {
      if (showFeedbackOnError) {
        setFeedback({
          tone: "error",
          message: `读取 History 数据失败：${getErrorMessage(error)}`,
        });
      }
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
          void loadHistoryData({ showLoading: true });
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

      void loadHistoryData({ showLoading: true, showRefreshing: false, isInitialLoad: true });
      return;
    }

    void loadHistoryData({ showRefreshing: false, showFeedbackOnError: false });
  }, [isActive]);

  useEffect(() => {
    if (!shouldWarmLoad || isActive || hasLoadedOnceRef.current || isInitialLoadInFlightRef.current) {
      return;
    }

    void loadHistoryData({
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
      void loadHistoryData({ showRefreshing: false, showFeedbackOnError: false });
    }, HISTORY_POLL_INTERVAL_MS);

    return () => {
      window.clearInterval(timerId);
    };
  }, [isActive]);

  if (isLoading) {
    return (
      <div className={pageLayouts.page}>
        <PageSection
          title="正在加载 History"
          description="正在读取活动日志与提醒历史。"
          badge={<PageChip>加载中</PageChip>}
        >
          <p className={pageStyles.muted}>历史页会并行拉取活动日志与提醒生命周期数据。</p>
        </PageSection>
      </div>
    );
  }

  return (
    <div className={pageLayouts.page}>
      {feedback ? <PageBanner tone={feedback.tone}>{feedback.message}</PageBanner> : null}

      <PageSection
        title="历史回顾"
        description="展示最近的活动日志与提醒记录，两列列表都按时间倒序排列。"
        action={
          <PageButton
            type="button"
            tone="headerGhost"
            onClick={() => {
              void loadHistoryData({ showRefreshing: true });
            }}
            isDisabled={isRefreshing}
            isLoading={isRefreshing}
          >
            手动刷新
          </PageButton>
        }
      >
        <p className={pageStyles.muted}>
          当前共加载 {activityLogs.length} 条活动日志、{reminderHistory.length} 条提醒历史，最近刷新于 {formatRefreshTime(lastRefreshedAt)}。
        </p>
      </PageSection>

      <section className={pageLayouts.twoColumnGrid}>
        <PageSection
          title="活动日志"
          description="展示 completed、snoozed、pause 等显式动作。"
          badge={<PageChip>{activityLogs.length} 条</PageChip>}
        >
          <ActivityLogList entries={activityLogs} />
        </PageSection>

        <PageSection
          title="提醒记录"
          description="展示 shown、acted、expired 等提醒生命周期。"
          badge={<PageChip>{reminderHistory.length} 条</PageChip>}
        >
          <ReminderHistoryList entries={reminderHistory} />
        </PageSection>
      </section>
    </div>
  );
}
