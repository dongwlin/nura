export type ReminderType = "water" | "break";

export interface ReminderStateDto {
  type: ReminderType;
  lastCompletedAt: string | null;
  scheduleAnchorAt: string | null;
  lastRemindedAt: string | null;
  nextDueAt: string | null;
  isPaused: boolean;
  pausedUntil: string | null;
  lastSnoozedAt: string | null;
  snoozeUntil: string | null;
  updatedAt: string;
}

export interface ActiveReminderPayload {
  type: ReminderType;
  isTest: boolean;
}
