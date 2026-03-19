import type { TodayStatsDto, WeekStatsDto } from "../types/stats";
import { invokeTauriCommand } from "./tauriApi";

export function getTodayStats() {
  return invokeTauriCommand<TodayStatsDto>("get_today_stats");
}

export function getWeekStats() {
  return invokeTauriCommand<WeekStatsDto>("get_week_stats");
}
