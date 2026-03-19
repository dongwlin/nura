import type { SettingsDto, UpdateSettingsInput } from "../types/settings";
import { invokeTauriCommand } from "./tauriApi";

export function getSettings() {
  return invokeTauriCommand<SettingsDto>("get_settings");
}

export function updateSettings(input: UpdateSettingsInput) {
  return invokeTauriCommand<SettingsDto>("update_settings", { input });
}

export function clearAllData() {
  return invokeTauriCommand<void>("clear_all_data");
}

export function clearTodayData() {
  return invokeTauriCommand<void>("clear_today_data");
}
