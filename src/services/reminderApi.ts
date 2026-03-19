import type { LogSource } from "../types/log";
import type { ActiveReminderPayload, ReminderStateDto, ReminderType } from "../types/reminder";
import { invokeTauriCommand } from "./tauriApi";

export function getReminderState() {
  return invokeTauriCommand<ReminderStateDto[]>("get_reminder_state");
}

export function logWater(source: LogSource) {
  return invokeTauriCommand<ReminderStateDto>("log_water", { source });
}

export function logBreak(source: LogSource) {
  return invokeTauriCommand<ReminderStateDto>("log_break", { source });
}

export function snoozeReminder(type: ReminderType, minutes: number, source: LogSource) {
  return invokeTauriCommand<ReminderStateDto>("snooze_reminder", { type, minutes, source });
}

export function pauseAll(minutes: number) {
  return invokeTauriCommand<ReminderStateDto[]>("pause_all", { minutes });
}

export function resumeAll() {
  return invokeTauriCommand<ReminderStateDto[]>("resume_all");
}

export function getActiveReminder() {
  return invokeTauriCommand<ActiveReminderPayload | null>("get_active_reminder");
}

export function clearActiveReminder() {
  return invokeTauriCommand<void>("clear_active_reminder");
}

export function showMainWindow() {
  return invokeTauriCommand<void>("show_main_window");
}

export function triggerTestReminder() {
  return invokeTauriCommand<void>("trigger_test_reminder");
}
