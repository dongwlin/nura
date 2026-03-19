import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  clearActiveReminder,
  getActiveReminder,
  logBreak,
  logWater,
  showMainWindow,
  snoozeReminder,
} from "./services/reminderApi";
import type { LogSource } from "./types/log";
import type { ActiveReminderPayload, ReminderType } from "./types/reminder";
import { pageStyles } from "./pages/pageClassNames";
import { PageBanner, PageButton, PageChip, PageSection } from "./pages/pageHeroUi";

const ACTIVE_REMINDER_EVENT = "reminder://active-changed";
const REMINDER_WINDOW_SOURCE: LogSource = "reminder_window";

function getReminderWindow() {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

function reminderTitle(reminderType: ReminderType) {
  return reminderType === "water" ? "喝水提醒" : "起身提醒";
}

function reminderDescription(reminderType: ReminderType) {
  return reminderType === "water"
    ? "该喝水了，记得补充一点水分。"
    : "该起身活动一下，放松肩颈和眼睛。";
}

function testReminderTitle(reminderType: ReminderType) {
  return reminderType === "water" ? "测试喝水提醒" : "测试起身提醒";
}

function testReminderDescription(reminderType: ReminderType) {
  return reminderType === "water"
    ? "这是一次测试提醒，用于验证提醒窗口和提示音，不会记录任何喝水数据。"
    : "这是一次测试提醒，用于验证提醒窗口和提示音，不会记录任何起身数据。";
}

export default function ReminderWindow() {
  const [activeReminder, setActiveReminder] = useState<ActiveReminderPayload | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [activeAction, setActiveAction] = useState<"complete" | "snooze" | "open" | null>(null);

  useEffect(() => {
    let isUnmounted = false;
    let unlisten: (() => void) | undefined;

    const bootstrap = async () => {
      try {
        const payload = await getActiveReminder();

        if (!isUnmounted) {
          setActiveReminder(payload);
        }
      } catch (error) {
        if (!isUnmounted) {
          setErrorMessage(`读取提醒状态失败：${String(error)}`);
        }
      }

      try {
        unlisten = await listen<ActiveReminderPayload>(ACTIVE_REMINDER_EVENT, (event) => {
          setActiveReminder(event.payload);
          setErrorMessage(null);
        });
      } catch (error) {
        if (!isUnmounted) {
          setErrorMessage(`监听提醒事件失败：${String(error)}`);
        }
      }
    };

    void bootstrap();

    return () => {
      isUnmounted = true;
      unlisten?.();
    };
  }, []);

  const hideReminderWindow = async () => {
    await clearActiveReminder();
    await getReminderWindow()?.hide();
    setActiveReminder(null);
  };

  const handleComplete = async () => {
    if (!activeReminder) {
      return;
    }

    setActiveAction("complete");
    setIsSubmitting(true);
    setErrorMessage(null);

    try {
      if (activeReminder.isTest) {
        await hideReminderWindow();
        return;
      }

      if (activeReminder.type === "water") {
        await logWater(REMINDER_WINDOW_SOURCE);
      } else {
        await logBreak(REMINDER_WINDOW_SOURCE);
      }

      await hideReminderWindow();
    } catch (error) {
      setErrorMessage(`记录提醒结果失败：${String(error)}`);
    } finally {
      setIsSubmitting(false);
      setActiveAction(null);
    }
  };

  const handleSnooze = async () => {
    if (!activeReminder) {
      return;
    }

    setActiveAction("snooze");
    setIsSubmitting(true);
    setErrorMessage(null);

    try {
      await snoozeReminder(activeReminder.type, 10, REMINDER_WINDOW_SOURCE);
      await hideReminderWindow();
    } catch (error) {
      setErrorMessage(`稍后提醒失败：${String(error)}`);
    } finally {
      setIsSubmitting(false);
      setActiveAction(null);
    }
  };

  const handleOpenMainWindow = async () => {
    setActiveAction("open");
    setIsSubmitting(true);
    setErrorMessage(null);

    try {
      await showMainWindow();
      setActiveReminder(null);
    } catch (error) {
      setErrorMessage(`打开主界面失败：${String(error)}`);
    } finally {
      setIsSubmitting(false);
      setActiveAction(null);
    }
  };

  const reminderType = activeReminder?.type;
  const isTestReminder = Boolean(activeReminder?.isTest);

  return (
    <div className="flex min-h-screen items-center justify-center bg-background px-4 py-6 text-foreground">
      <div className="w-full max-w-md">
        <PageSection
          title={
            reminderType
              ? isTestReminder
                ? testReminderTitle(reminderType)
                : reminderTitle(reminderType)
              : "当前没有待处理提醒"
          }
          description={
            reminderType
              ? isTestReminder
                ? testReminderDescription(reminderType)
                : reminderDescription(reminderType)
              : "下一次到期提醒会在这里显示，并提供完成或稍后 10 分钟的快捷动作。"
          }
          badge={<PageChip tone={isTestReminder ? "warning" : "primary"}>{isTestReminder ? "测试提醒" : "提醒"}</PageChip>}
          className="shadow-lg"
        >
          <p className={pageStyles.overline}>{isTestReminder ? "nura test reminder" : "nura reminder"}</p>

          {errorMessage ? <PageBanner tone="error">{errorMessage}</PageBanner> : null}

          {isTestReminder ? (
            <PageButton
              type="button"
              tone="primary"
              onClick={() => {
                void handleComplete();
              }}
              isDisabled={!reminderType || isSubmitting}
              isLoading={activeAction === "complete"}
            >
              关闭测试提醒
            </PageButton>
          ) : (
            <div className="grid gap-3 sm:grid-cols-2">
              <PageButton
                type="button"
                tone="primary"
                onClick={() => {
                  void handleComplete();
                }}
                isDisabled={!reminderType || isSubmitting}
                isLoading={activeAction === "complete"}
              >
                完成
              </PageButton>
              <PageButton
                type="button"
                tone="secondary"
                onClick={() => {
                  void handleSnooze();
                }}
                isDisabled={!reminderType || isSubmitting}
                isLoading={activeAction === "snooze"}
              >
                稍后 10 分钟
              </PageButton>
            </div>
          )}

          <PageButton
            type="button"
            tone="ghost"
            onClick={() => {
              void handleOpenMainWindow();
            }}
            isDisabled={isSubmitting}
            isLoading={activeAction === "open"}
          >
            打开主界面
          </PageButton>
        </PageSection>
      </div>
    </div>
  );
}
