import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { getReminderState, triggerTestReminder } from "../services/reminderApi";
import { getSettings } from "../services/settingsApi";
import { getTodayStats } from "../services/statsApi";
import type { ReminderStateDto } from "../types/reminder";
import type { SettingsDto } from "../types/settings";
import type { TodayStatsDto } from "../types/stats";
import DashboardPage from "./Dashboard";

vi.mock("../services/reminderApi", () => ({
  getReminderState: vi.fn(),
  logBreak: vi.fn(),
  logWater: vi.fn(),
  pauseAll: vi.fn(),
  resumeAll: vi.fn(),
  snoozeReminder: vi.fn(),
  triggerTestReminder: vi.fn(),
}));

vi.mock("../services/settingsApi", () => ({
  getSettings: vi.fn(),
}));

vi.mock("../services/statsApi", () => ({
  getTodayStats: vi.fn(),
}));

const mockedGetReminderState = vi.mocked(getReminderState);
const mockedTriggerTestReminder = vi.mocked(triggerTestReminder);
const mockedGetSettings = vi.mocked(getSettings);
const mockedGetTodayStats = vi.mocked(getTodayStats);

const BASE_TIME = new Date("2026-03-19T08:00:00.000Z");

const settingsFixture: SettingsDto = {
  waterIntervalMinutes: 45,
  breakIntervalMinutes: 60,
  waterEnabled: true,
  breakEnabled: true,
  quietHoursEnabled: false,
  quietStartTime: "22:30",
  quietEndTime: "08:00",
  idlePauseEnabled: false,
  idleThresholdMinutes: 10,
  autoStartEnabled: false,
  reminderSoundEnabled: true,
  createdAt: "2026-03-19T07:00:00.000Z",
  updatedAt: "2026-03-19T07:30:00.000Z",
};

const reminderStateFixture: ReminderStateDto[] = [
  {
    type: "water",
    lastCompletedAt: "2026-03-19T07:30:00.000Z",
    lastRemindedAt: null,
    nextDueAt: "2026-03-19T08:25:00.000Z",
    isPaused: false,
    pausedUntil: null,
    lastSnoozedAt: null,
    snoozeUntil: null,
    updatedAt: "2026-03-19T08:00:00.000Z",
  },
  {
    type: "break",
    lastCompletedAt: "2026-03-19T07:00:00.000Z",
    lastRemindedAt: null,
    nextDueAt: "2026-03-19T09:00:00.000Z",
    isPaused: false,
    pausedUntil: null,
    lastSnoozedAt: null,
    snoozeUntil: null,
    updatedAt: "2026-03-19T08:00:00.000Z",
  },
];

const todayStatsFixture: TodayStatsDto = {
  waterCompletedCount: 3,
  breakCompletedCount: 2,
  totalCompletedCount: 5,
  snoozedCount: 1,
  averageResponseSeconds: 90,
};

describe("DashboardPage", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(BASE_TIME);
    mockedGetSettings.mockResolvedValue(settingsFixture);
    mockedGetReminderState.mockResolvedValue(reminderStateFixture);
    mockedGetTodayStats.mockResolvedValue(todayStatsFixture);
    mockedTriggerTestReminder.mockResolvedValue();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders countdowns and quick actions from loaded reminder data", async () => {
    render(<DashboardPage />);

    expect(await screen.findByText("25 分钟后")).toBeInTheDocument();
    expect(screen.getByText("1 小时后")).toBeInTheDocument();
    expect(screen.getByText("今日共完成 5 次，snooze 1 次。", { exact: false })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "我刚喝水了" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "我刚起身了" })).toBeEnabled();
  });

  it("shows no record copy when today counts are cleared but reminder state still has timestamps", async () => {
    mockedGetTodayStats.mockResolvedValue({
      waterCompletedCount: 0,
      breakCompletedCount: 0,
      totalCompletedCount: 0,
      snoozedCount: 0,
      averageResponseSeconds: null,
    });

    render(<DashboardPage />);

    expect(await screen.findAllByText("今天还没有记录")).toHaveLength(2);
  });

  it("triggers a test reminder from the quick actions area", async () => {
    render(<DashboardPage />);

    fireEvent.click(await screen.findByRole("button", { name: "测试提醒" }));

    await waitFor(() => {
      expect(mockedTriggerTestReminder).toHaveBeenCalledTimes(1);
    });

    expect(await screen.findByText("已触发一次测试提醒，将显示提醒窗口并播放提示音。")).toBeInTheDocument();
  });
});
