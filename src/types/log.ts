import type { ReminderType } from "./reminder";

export type LogAction = "completed" | "snoozed" | "skipped" | "auto_reset";

export type LogSource = "manual" | "tray" | "notification" | "system" | "reminder_window";

export type ReminderHistoryStatus = "shown" | "acted" | "expired";

export type ReminderHistoryAction = "completed" | "snoozed" | "ignored";

export interface ActivityLogDto {
  id: number;
  type: ReminderType;
  action: LogAction;
  source: LogSource;
  occurredAt: string;
  relatedReminderId: number | null;
  note: string | null;
}

export interface ReminderHistoryDto {
  id: number;
  type: ReminderType;
  triggeredAt: string;
  status: ReminderHistoryStatus;
  actionTaken: ReminderHistoryAction | null;
  actionTakenAt: string | null;
}
