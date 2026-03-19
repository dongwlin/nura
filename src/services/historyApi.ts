import type { ActivityLogDto, ReminderHistoryDto } from "../types/log";
import { invokeTauriCommand } from "./tauriApi";

const DEFAULT_PAGE_SIZE = 50;
const DEFAULT_OFFSET = 0;

export function getRecentLogs(limit = DEFAULT_PAGE_SIZE, offset = DEFAULT_OFFSET) {
  return invokeTauriCommand<ActivityLogDto[]>("get_recent_logs", { limit, offset });
}

export function getRecentReminders(limit = DEFAULT_PAGE_SIZE, offset = DEFAULT_OFFSET) {
  return invokeTauriCommand<ReminderHistoryDto[]>("get_recent_reminders", { limit, offset });
}
