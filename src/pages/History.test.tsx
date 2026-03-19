import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getRecentLogs, getRecentReminders } from "../services/historyApi";
import type { ActivityLogDto, ReminderHistoryDto } from "../types/log";
import HistoryPage from "./History";

vi.mock("../services/historyApi", () => ({
  getRecentLogs: vi.fn(),
  getRecentReminders: vi.fn(),
}));

const mockedGetRecentLogs = vi.mocked(getRecentLogs);
const mockedGetRecentReminders = vi.mocked(getRecentReminders);

const activityLogFixture: ActivityLogDto[] = [
  {
    id: 1,
    type: "water",
    action: "completed",
    source: "manual",
    occurredAt: "2026-03-19T08:10:00.000Z",
    relatedReminderId: 7,
    note: null,
  },
  {
    id: 2,
    type: "break",
    action: "snoozed",
    source: "tray",
    occurredAt: "2026-03-19T08:40:00.000Z",
    relatedReminderId: 8,
    note: "会议中",
  },
];

const reminderHistoryFixture: ReminderHistoryDto[] = [
  {
    id: 7,
    type: "water",
    triggeredAt: "2026-03-19T08:05:00.000Z",
    status: "acted",
    actionTaken: "completed",
    actionTakenAt: "2026-03-19T08:10:00.000Z",
  },
  {
    id: 8,
    type: "break",
    triggeredAt: "2026-03-19T08:35:00.000Z",
    status: "shown",
    actionTaken: null,
    actionTakenAt: null,
  },
];

describe("HistoryPage", () => {
  beforeEach(() => {
    mockedGetRecentLogs.mockResolvedValue(activityLogFixture);
    mockedGetRecentReminders.mockResolvedValue(reminderHistoryFixture);
  });

  it("renders recent activity and reminder history in descending time order", async () => {
    render(<HistoryPage />);

    expect(await screen.findByText(/当前共加载 2 条活动日志、2 条提醒历史/)).toBeInTheDocument();

    const activityCard = screen.getByText("活动日志").closest("article");
    const reminderCard = screen.getByText("提醒记录").closest("article");

    expect(activityCard).not.toBeNull();
    expect(reminderCard).not.toBeNull();

    const [latestActivity] = within(activityCard as HTMLElement).getAllByRole("listitem");
    const [latestReminder] = within(reminderCard as HTMLElement).getAllByRole("listitem");

    expect(latestActivity).toHaveTextContent("起身 · 已稍后提醒");
    expect(latestActivity).toHaveTextContent("来源：托盘");
    expect(latestReminder).toHaveTextContent("起身提醒 · 已触发");
    expect(latestReminder).toHaveTextContent("提醒已触发，等待完成或稍后处理。");
  });
});
