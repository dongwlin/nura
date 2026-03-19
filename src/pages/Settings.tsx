import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { triggerTestReminder } from "../services/reminderApi";
import { clearAllData, clearTodayData, getSettings, updateSettings } from "../services/settingsApi";
import type { SettingsDto, UpdateSettingsInput } from "../types/settings";
import { pageLayouts, pageStyles } from "./pageClassNames";
import { PageBanner, PageButton, PageChip, PageInput, PageSection, PageSwitch } from "./pageHeroUi";

type SettingsFeedback = {
  tone: "success" | "error";
  message: string;
};

type SettingsPageProps = {
  isActive?: boolean;
  shouldWarmLoad?: boolean;
  onInitialLoadSettled?: () => void;
};

type DataClearAction = "all" | "today";

type ValidationErrors = Partial<
  Record<"waterIntervalMinutes" | "breakIntervalMinutes" | "idleThresholdMinutes" | "quietStartTime" | "quietEndTime", string>
>;

const CLOCK_TIME_PATTERN = /^([01]\d|2[0-3]):[0-5]\d$/;
const SETTINGS_POLL_INTERVAL_MS = 15_000;

function getErrorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

function toUpdateSettingsInput(settings: SettingsDto): UpdateSettingsInput {
  return {
    waterIntervalMinutes: settings.waterIntervalMinutes,
    breakIntervalMinutes: settings.breakIntervalMinutes,
    waterEnabled: settings.waterEnabled,
    breakEnabled: settings.breakEnabled,
    quietHoursEnabled: settings.quietHoursEnabled,
    quietStartTime: settings.quietStartTime,
    quietEndTime: settings.quietEndTime,
    idlePauseEnabled: settings.idlePauseEnabled,
    idleThresholdMinutes: settings.idleThresholdMinutes,
    autoStartEnabled: settings.autoStartEnabled,
    reminderSoundEnabled: settings.reminderSoundEnabled,
  };
}

function isPositiveInteger(value: number) {
  return Number.isInteger(value) && value > 0;
}

function isValidClockTime(value: string) {
  return CLOCK_TIME_PATTERN.test(value);
}

function validateDraft(draft: UpdateSettingsInput): ValidationErrors {
  const errors: ValidationErrors = {};

  if (!isPositiveInteger(draft.waterIntervalMinutes)) {
    errors.waterIntervalMinutes = "请输入大于 0 的整数分钟数。";
  }

  if (!isPositiveInteger(draft.breakIntervalMinutes)) {
    errors.breakIntervalMinutes = "请输入大于 0 的整数分钟数。";
  }

  if (!isPositiveInteger(draft.idleThresholdMinutes)) {
    errors.idleThresholdMinutes = "请输入大于 0 的整数分钟数。";
  }

  if (draft.quietHoursEnabled) {
    if (!isValidClockTime(draft.quietStartTime)) {
      errors.quietStartTime = "请输入有效的开始时间。";
    }

    if (!isValidClockTime(draft.quietEndTime)) {
      errors.quietEndTime = "请输入有效的结束时间。";
    }
  }

  return errors;
}

function isDraftMatchingSettings(settings: SettingsDto, draft: UpdateSettingsInput) {
  return (
    settings.waterIntervalMinutes === draft.waterIntervalMinutes &&
    settings.breakIntervalMinutes === draft.breakIntervalMinutes &&
    settings.waterEnabled === draft.waterEnabled &&
    settings.breakEnabled === draft.breakEnabled &&
    settings.quietHoursEnabled === draft.quietHoursEnabled &&
    settings.quietStartTime === draft.quietStartTime &&
    settings.quietEndTime === draft.quietEndTime &&
    settings.idlePauseEnabled === draft.idlePauseEnabled &&
    settings.idleThresholdMinutes === draft.idleThresholdMinutes &&
    settings.autoStartEnabled === draft.autoStartEnabled &&
    settings.reminderSoundEnabled === draft.reminderSoundEnabled
  );
}

function formatStatusLabel(enabled: boolean) {
  return enabled ? "已启用" : "已关闭";
}

function formatSavedAt(timestamp: string) {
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
  });
}

function parseNumberInput(value: string) {
  return value === "" ? Number.NaN : Number(value);
}

export default function SettingsPage({
  isActive = true,
  shouldWarmLoad = false,
  onInitialLoadSettled,
}: SettingsPageProps) {
  const [settings, setSettings] = useState<SettingsDto | null>(null);
  const [draft, setDraft] = useState<UpdateSettingsInput | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [isTriggeringTestReminder, setIsTriggeringTestReminder] = useState(false);
  const [pendingDataClearAction, setPendingDataClearAction] = useState<DataClearAction | null>(null);
  const [isClearingData, setIsClearingData] = useState(false);
  const [feedback, setFeedback] = useState<SettingsFeedback | null>(null);
  const hasLoadedOnceRef = useRef(false);
  const hasReportedInitialLoadSettledRef = useRef(false);
  const isInitialLoadInFlightRef = useRef(false);
  const wasActiveRef = useRef(false);

  async function loadSettings(options?: {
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
      const nextSettings = await getSettings();
      setSettings(nextSettings);
      setDraft(toUpdateSettingsInput(nextSettings));
      setFeedback(null);
      hasLoadedOnceRef.current = true;
      return nextSettings;
    } catch (error) {
      if (showFeedbackOnError) {
        setFeedback({
          tone: "error",
          message: `读取设置失败：${getErrorMessage(error)}`,
        });
      }
      return null;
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
          void loadSettings({ showLoading: true });
        }
      }
    }
  }

  function updateDraftValue<K extends keyof UpdateSettingsInput>(field: K, value: UpdateSettingsInput[K]) {
    setDraft((currentDraft) => {
      if (!currentDraft) {
        return currentDraft;
      }

      return {
        ...currentDraft,
        [field]: value,
      };
    });
    setPendingDataClearAction(null);
    setFeedback(null);
  }

  function restoreDraft() {
    if (!settings) {
      return;
    }

    setDraft(toUpdateSettingsInput(settings));
    setPendingDataClearAction(null);
    setFeedback(null);
  }

  function beginDataClear(action: DataClearAction) {
    if (isBusy || hasUnsavedChanges) {
      return;
    }

    setPendingDataClearAction(action);
    setFeedback(null);
  }

  function cancelDataClear() {
    if (isClearingData) {
      return;
    }

    setPendingDataClearAction(null);
  }

  async function confirmDataClear() {
    if (!pendingDataClearAction || isBusy || hasUnsavedChanges) {
      return;
    }

    setIsClearingData(true);
    setFeedback(null);

    try {
      if (pendingDataClearAction === "all") {
        await clearAllData();
        setFeedback({
          tone: "success",
          message: "全部历史与统计数据已清空。",
        });
      } else {
        await clearTodayData();
        setFeedback({
          tone: "success",
          message: "今日数据已清空。",
        });
      }

      setPendingDataClearAction(null);
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `清空数据失败：${getErrorMessage(error)}`,
      });
    } finally {
      setIsClearingData(false);
    }
  }

  async function handleTriggerTestReminder() {
    if (!settings || isBusy) {
      return;
    }

    setIsTriggeringTestReminder(true);
    setFeedback(null);

    try {
      await triggerTestReminder();
      setFeedback({
        tone: "success",
        message: settings.reminderSoundEnabled
          ? "已触发一次测试提醒，将显示提醒窗口并播放提示音。"
          : "已触发一次测试提醒，将显示提醒窗口。当前提醒声音已关闭，本次不会播放提示音。",
      });
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `触发测试提醒失败：${getErrorMessage(error)}`,
      });
    } finally {
      setIsTriggeringTestReminder(false);
    }
  }

  const validationErrors = draft ? validateDraft(draft) : {};
  const hasValidationErrors = Object.keys(validationErrors).length > 0;
  const hasUnsavedChanges = settings && draft ? !isDraftMatchingSettings(settings, draft) : false;
  const quietHoursNoEffect = Boolean(
    draft &&
      draft.quietHoursEnabled &&
      isValidClockTime(draft.quietStartTime) &&
      isValidClockTime(draft.quietEndTime) &&
      draft.quietStartTime === draft.quietEndTime,
  );
  const isBusy = isLoading || isRefreshing || isSaving || isTriggeringTestReminder || isClearingData;
  const isDataClearDisabled = isBusy || hasUnsavedChanges;
  const pendingDataClearTitle = pendingDataClearAction === "all" ? "确认清空全部数据？" : "确认清空今日数据？";
  const pendingDataClearDescription =
    pendingDataClearAction === "all"
      ? "这会清空全部历史与统计记录，但不会重置提醒设置、提醒状态或系统开机自启。"
      : "这会清空按本地当天口径计算的历史与统计记录，不会影响其他日期数据。";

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

      void loadSettings({ showLoading: true, showRefreshing: false, isInitialLoad: true });
      return;
    }

    if (hasUnsavedChanges || isSaving || isClearingData) {
      return;
    }

    void loadSettings({ showRefreshing: false, showFeedbackOnError: false });
  }, [isActive, hasUnsavedChanges, isSaving, isClearingData]);

  useEffect(() => {
    if (
      !shouldWarmLoad ||
      isActive ||
      hasLoadedOnceRef.current ||
      isInitialLoadInFlightRef.current ||
      hasUnsavedChanges ||
      isSaving ||
      isClearingData
    ) {
      return;
    }

    void loadSettings({
      showLoading: true,
      showRefreshing: false,
      showFeedbackOnError: false,
      isInitialLoad: true,
    });
  }, [hasUnsavedChanges, isActive, isClearingData, isSaving, shouldWarmLoad]);

  useEffect(() => {
    if (!isActive) {
      return;
    }

    if (hasUnsavedChanges || isSaving || isClearingData) {
      return;
    }

    const timerId = window.setInterval(() => {
      void loadSettings({ showRefreshing: false, showFeedbackOnError: false });
    }, SETTINGS_POLL_INTERVAL_MS);

    return () => {
      window.clearInterval(timerId);
    };
  }, [hasUnsavedChanges, isSaving, isClearingData, isActive]);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    if (!settings || !draft || isBusy || !hasUnsavedChanges || hasValidationErrors) {
      return;
    }

    setIsSaving(true);
    setFeedback(null);

    const requestedAutoStartEnabled = draft.autoStartEnabled;

    try {
      const updatedSettings = await updateSettings(draft);
      const refreshedSettings = await loadSettings({ showRefreshing: false });

      if (!refreshedSettings) {
        setSettings(updatedSettings);
        setDraft(toUpdateSettingsInput(updatedSettings));
        setFeedback({
          tone: "error",
          message: "设置已保存，但重新同步最新状态失败，请手动刷新后确认结果。",
        });
        return;
      }

      if (requestedAutoStartEnabled !== refreshedSettings.autoStartEnabled) {
        setFeedback({
          tone: "error",
          message: `其余设置已保存，但系统开机自启未按预期生效。当前实际状态为${refreshedSettings.autoStartEnabled ? "已启用" : "已关闭"}。`,
        });
        return;
      }

      setFeedback({
        tone: "success",
        message: "设置已保存，并已同步为系统当前状态。",
      });
    } catch (error) {
      setFeedback({
        tone: "error",
        message: `保存设置失败：${getErrorMessage(error)}`,
      });
    } finally {
      setIsSaving(false);
    }
  }

  if (isLoading) {
    return (
      <div className={pageLayouts.page}>
        <PageSection
          title="正在加载 Settings"
          description="正在读取提醒配置与系统真实状态。"
          badge={<PageChip>加载中</PageChip>}
        >
          <p className={pageStyles.muted}>主窗口会先拿到最新设置，再根据真实状态回填表单。</p>
        </PageSection>
      </div>
    );
  }

  if (!settings || !draft) {
    return (
      <div className={pageLayouts.page}>
        {feedback ? <PageBanner tone={feedback.tone}>{feedback.message}</PageBanner> : null}

        <PageSection
          title="暂时无法显示设置"
          description="请重新拉取一次设置，确认后端状态是否可用。"
          action={
            <PageButton
              type="button"
              tone="primary"
              onClick={() => {
                void loadSettings({ showLoading: true, showRefreshing: false });
              }}
              isDisabled={isRefreshing || isSaving}
            >
              重新加载
            </PageButton>
          }
        >
          <p className={pageStyles.muted}>如果问题持续存在，通常意味着后端状态尚未就绪。</p>
        </PageSection>
      </div>
    );
  }

  return (
    <form className={pageLayouts.page} onSubmit={handleSubmit}>
      {feedback ? <PageBanner tone={feedback.tone}>{feedback.message}</PageBanner> : null}

      <section className={pageLayouts.twoColumnGrid}>
        <PageSection title="喝水提醒" description="配置喝水提醒的开关与提醒节奏。" badge={<PageChip>喝水</PageChip>}>
          <div className={pageLayouts.simpleList}>
            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="water-enabled-label" className={pageStyles.label}>提醒开关</span>
                <p className={pageStyles.muted}>关闭后不会为喝水提醒安排新的调度。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="water-enabled-label"
                  isSelected={draft.waterEnabled}
                  onValueChange={(value) => updateDraftValue("waterEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.waterEnabled)}
                </PageSwitch>
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <label className={pageStyles.label} htmlFor="water-interval-minutes">
                  提醒间隔
                </label>
                <p className={pageStyles.muted}>单位：分钟，必须为正整数。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageInput
                  id="water-interval-minutes"
                  type="number"
                  min={1}
                  step={1}
                  inputMode="numeric"
                  value={Number.isNaN(draft.waterIntervalMinutes) ? "" : String(draft.waterIntervalMinutes)}
                  onChange={(event) => updateDraftValue("waterIntervalMinutes", parseNumberInput(event.target.value))}
                  isDisabled={isBusy}
                  isInvalid={Boolean(validationErrors.waterIntervalMinutes)}
                  errorMessage={validationErrors.waterIntervalMinutes}
                />
              </div>
            </div>
          </div>
        </PageSection>

        <PageSection title="起身提醒" description="配置起身提醒的开关与提醒节奏。" badge={<PageChip>起身</PageChip>}>
          <div className={pageLayouts.simpleList}>
            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="break-enabled-label" className={pageStyles.label}>提醒开关</span>
                <p className={pageStyles.muted}>关闭后不会为起身提醒安排新的调度。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="break-enabled-label"
                  isSelected={draft.breakEnabled}
                  onValueChange={(value) => updateDraftValue("breakEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.breakEnabled)}
                </PageSwitch>
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <label className={pageStyles.label} htmlFor="break-interval-minutes">
                  提醒间隔
                </label>
                <p className={pageStyles.muted}>单位：分钟，必须为正整数。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageInput
                  id="break-interval-minutes"
                  type="number"
                  min={1}
                  step={1}
                  inputMode="numeric"
                  value={Number.isNaN(draft.breakIntervalMinutes) ? "" : String(draft.breakIntervalMinutes)}
                  onChange={(event) => updateDraftValue("breakIntervalMinutes", parseNumberInput(event.target.value))}
                  isDisabled={isBusy}
                  isInvalid={Boolean(validationErrors.breakIntervalMinutes)}
                  errorMessage={validationErrors.breakIntervalMinutes}
                />
              </div>
            </div>
          </div>
        </PageSection>

        <PageSection title="静默时段" description="开启后，在该时段内暂停提醒弹窗。支持跨午夜。" badge={<PageChip>静默</PageChip>}>
          <div className={pageLayouts.simpleList}>
            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="quiet-enabled-label" className={pageStyles.label}>静默开关</span>
                <p className={pageStyles.muted}>开始与结束时间相同会等同于不生效。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="quiet-enabled-label"
                  isSelected={draft.quietHoursEnabled}
                  onValueChange={(value) => updateDraftValue("quietHoursEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.quietHoursEnabled)}
                </PageSwitch>
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <label className={pageStyles.label} htmlFor="quiet-start-time">
                  开始时间
                </label>
                <p className={pageStyles.muted}>24 小时制时间，例如 22:30。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageInput
                  id="quiet-start-time"
                  type="time"
                  value={draft.quietStartTime}
                  onChange={(event) => updateDraftValue("quietStartTime", event.target.value)}
                  isDisabled={isBusy}
                  isInvalid={Boolean(validationErrors.quietStartTime)}
                  errorMessage={validationErrors.quietStartTime}
                />
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <label className={pageStyles.label} htmlFor="quiet-end-time">
                  结束时间
                </label>
                <p className={pageStyles.muted}>24 小时制时间，例如 08:00。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageInput
                  id="quiet-end-time"
                  type="time"
                  value={draft.quietEndTime}
                  onChange={(event) => updateDraftValue("quietEndTime", event.target.value)}
                  isDisabled={isBusy}
                  isInvalid={Boolean(validationErrors.quietEndTime)}
                  errorMessage={validationErrors.quietEndTime}
                />
                {quietHoursNoEffect ? <p className={pageStyles.subtle}>开始与结束时间相同，静默时段会等同于不生效。</p> : null}
              </div>
            </div>
          </div>
        </PageSection>

        <PageSection title="系统行为" description="配置空闲暂停与系统开机自启行为。" badge={<PageChip>系统</PageChip>}>
          <div className={pageLayouts.simpleList}>
            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="idle-pause-label" className={pageStyles.label}>空闲暂停</span>
                <p className={pageStyles.muted}>检测到用户空闲时，会按阈值自动暂停提醒。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="idle-pause-label"
                  isSelected={draft.idlePauseEnabled}
                  onValueChange={(value) => updateDraftValue("idlePauseEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.idlePauseEnabled)}
                </PageSwitch>
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <label className={pageStyles.label} htmlFor="idle-threshold-minutes">
                  空闲阈值
                </label>
                <p className={pageStyles.muted}>单位：分钟，必须为正整数。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageInput
                  id="idle-threshold-minutes"
                  type="number"
                  min={1}
                  step={1}
                  inputMode="numeric"
                  value={Number.isNaN(draft.idleThresholdMinutes) ? "" : String(draft.idleThresholdMinutes)}
                  onChange={(event) => updateDraftValue("idleThresholdMinutes", parseNumberInput(event.target.value))}
                  isDisabled={isBusy}
                  isInvalid={Boolean(validationErrors.idleThresholdMinutes)}
                  errorMessage={validationErrors.idleThresholdMinutes}
                />
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="reminder-sound-label" className={pageStyles.label}>提醒声音</span>
                <p className={pageStyles.muted}>开启后优先使用系统通知声音，并额外播放应用内提示音兜底。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="reminder-sound-label"
                  isSelected={draft.reminderSoundEnabled}
                  onValueChange={(value) => updateDraftValue("reminderSoundEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.reminderSoundEnabled)}
                </PageSwitch>
              </div>
            </div>

            <div className={pageStyles.fieldRow}>
              <div className={pageStyles.fieldCopy}>
                <span id="auto-start-label" className={pageStyles.label}>开机自启</span>
                <p className={pageStyles.muted}>保存后会按系统真实状态回写，可能与提交值不同。</p>
              </div>
              <div className={pageStyles.fieldControl}>
                <PageSwitch
                  aria-labelledby="auto-start-label"
                  isSelected={draft.autoStartEnabled}
                  onValueChange={(value) => updateDraftValue("autoStartEnabled", value)}
                  isDisabled={isBusy}
                >
                  {formatStatusLabel(draft.autoStartEnabled)}
                </PageSwitch>
              </div>
            </div>
          </div>
        </PageSection>
      </section>

      <PageSection
        title="保存与同步"
        description="保存后会重新读取后端确认值，并以最新 canonical 设置覆盖表单。"
        badge={
          <PageChip tone={isSaving ? "primary" : hasUnsavedChanges ? "warning" : "success"}>
            {isSaving ? "保存中" : isRefreshing ? "同步中" : hasUnsavedChanges ? "有未保存变更" : "已同步"}
          </PageChip>
        }
      >
        <div className={pageLayouts.actionGrid}>
          <PageButton
            type="submit"
            tone="primary"
            isDisabled={isBusy || !hasUnsavedChanges || hasValidationErrors}
            isLoading={isSaving}
          >
            保存设置
          </PageButton>
          <PageButton
            type="button"
            tone="secondary"
            onClick={restoreDraft}
            isDisabled={isBusy || !hasUnsavedChanges}
          >
            还原
          </PageButton>
          <PageButton
            type="button"
            tone="ghost"
            onClick={() => {
              void loadSettings({ showRefreshing: true });
            }}
            isDisabled={isBusy}
            isLoading={isRefreshing}
            className="sm:col-span-2"
          >
            手动刷新
          </PageButton>
        </div>

        <p className={pageStyles.muted}>
          {hasUnsavedChanges
            ? "当前草稿尚未保存。保存后会以后端确认过的结果覆盖本地表单。"
            : `当前表单已与最近一次同步的设置一致（最近保存于 ${formatSavedAt(settings.updatedAt)}）。`}
        </p>
      </PageSection>

      <PageSection
        title="提醒测试"
        description="用当前已保存的配置触发一次测试提醒，验证提醒窗口与提示音。"
        badge={<PageChip tone="warning">验证</PageChip>}
      >
        <div className={pageLayouts.actionGrid}>
          <PageButton
            type="button"
            tone="secondary"
            className="sm:col-span-2"
            onClick={() => {
              void handleTriggerTestReminder();
            }}
            isDisabled={isBusy}
            isLoading={isTriggeringTestReminder}
          >
            测试提醒
          </PageButton>
        </div>

        <p className={pageStyles.muted}>
          {hasUnsavedChanges
            ? "测试提醒会使用当前已保存的配置；如果你刚修改了声音或其他设置，请先保存后再验证。"
            : "测试提醒不会写入喝水/起身历史记录，只用于验证提醒窗口与提示音。"}
        </p>
      </PageSection>

      <PageSection title="数据管理" description="只清理历史与统计记录，不会重置当前设置或系统开机自启。" badge={<PageChip>数据</PageChip>}>
        <div className={pageLayouts.actionGrid}>
          <PageButton
            type="button"
            tone="danger"
            onClick={() => beginDataClear("all")}
            isDisabled={isDataClearDisabled}
            isLoading={isClearingData && pendingDataClearAction === "all"}
          >
            清空全部数据
          </PageButton>
          <PageButton
            type="button"
            tone="dangerGhost"
            onClick={() => beginDataClear("today")}
            isDisabled={isDataClearDisabled}
            isLoading={isClearingData && pendingDataClearAction === "today"}
          >
            仅清空当天数据
          </PageButton>
        </div>

        <p className={pageStyles.muted}>
          {hasUnsavedChanges
            ? "请先保存或还原当前草稿，再执行数据清理。"
            : "“清空全部数据”会删除全部历史/统计记录；“仅清空当天数据”只删除今天的数据。"}
        </p>

        {pendingDataClearAction ? (
          <div className="space-y-4 rounded-2xl border border-danger/20 bg-danger/10 p-4" role="alert">
            <div className="space-y-2">
              <p className={pageStyles.label}>{pendingDataClearTitle}</p>
              <p className={pageStyles.muted}>{pendingDataClearDescription}</p>
            </div>
            <div className={pageLayouts.actionGrid}>
              <PageButton
                type="button"
                tone="danger"
                onClick={() => void confirmDataClear()}
                isDisabled={isBusy}
                isLoading={isClearingData}
              >
                确认清空
              </PageButton>
              <PageButton
                type="button"
                tone="secondary"
                onClick={cancelDataClear}
                isDisabled={isBusy}
              >
                取消
              </PageButton>
            </div>
          </div>
        ) : null}
      </PageSection>
    </form>
  );
}
