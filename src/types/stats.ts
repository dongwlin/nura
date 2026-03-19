export interface TodayStatsDto {
  waterCompletedCount: number;
  breakCompletedCount: number;
  totalCompletedCount: number;
  snoozedCount: number;
  averageResponseSeconds: number | null;
}

export interface DailyTrendPointDto {
  date: string;
  waterCompletedCount: number;
  breakCompletedCount: number;
  totalCompletedCount: number;
}

export interface WeekStatsDto {
  waterCompletedCount: number;
  breakCompletedCount: number;
  totalCompletedCount: number;
  snoozedCount: number;
  averageResponseSeconds: number | null;
  dailyTrend: DailyTrendPointDto[];
}
