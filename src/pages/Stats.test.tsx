import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getTodayStats, getWeekStats } from "../services/statsApi";
import type { TodayStatsDto, WeekStatsDto } from "../types/stats";
import StatsPage from "./Stats";

vi.mock("../services/statsApi", () => ({
  getTodayStats: vi.fn(),
  getWeekStats: vi.fn(),
}));

const mockedGetTodayStats = vi.mocked(getTodayStats);
const mockedGetWeekStats = vi.mocked(getWeekStats);

const todayStatsFixture: TodayStatsDto = {
  waterCompletedCount: 3,
  breakCompletedCount: 2,
  totalCompletedCount: 5,
  snoozedCount: 1,
  averageResponseSeconds: 45,
};

const weekStatsFixture: WeekStatsDto = {
  waterCompletedCount: 6,
  breakCompletedCount: 3,
  totalCompletedCount: 9,
  snoozedCount: 4,
  averageResponseSeconds: 125,
  dailyTrend: [
    {
      date: "2026-03-18",
      waterCompletedCount: 2,
      breakCompletedCount: 1,
      totalCompletedCount: 3,
    },
    {
      date: "2026-03-19",
      waterCompletedCount: 4,
      breakCompletedCount: 2,
      totalCompletedCount: 6,
    },
  ],
};

describe("StatsPage", () => {
  beforeEach(() => {
    mockedGetTodayStats.mockResolvedValue(todayStatsFixture);
    mockedGetWeekStats.mockResolvedValue(weekStatsFixture);
  });

  it("renders summary metrics and the recent trend data", async () => {
    render(<StatsPage />);

    expect(await screen.findByText(/今日完成 5 次，本周完成 9 次/)).toBeInTheDocument();
    expect(screen.getByText("2 分 5 秒")).toBeInTheDocument();
    expect(screen.getByText("今日平均 45 秒")).toBeInTheDocument();
    expect(screen.getByText("最近 7 天共完成 9 次，活跃日 2 \/ 2 天。")).toBeInTheDocument();

    const trendCard = screen.getByText("近 7 天趋势").closest("article");
    expect(trendCard).not.toBeNull();
    expect(within(trendCard as HTMLElement).getAllByRole("listitem")).toHaveLength(2);
  });
});
