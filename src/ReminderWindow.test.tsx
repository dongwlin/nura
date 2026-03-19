import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  clearActiveReminder,
  getActiveReminder,
  logBreak,
  logWater,
  snoozeReminder,
} from "./services/reminderApi";
import ReminderWindow from "./ReminderWindow";

const { mockedHide } = vi.hoisted(() => ({
  mockedHide: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    hide: mockedHide,
  }),
}));

vi.mock("./services/reminderApi", () => ({
  clearActiveReminder: vi.fn(),
  getActiveReminder: vi.fn(),
  logBreak: vi.fn(),
  logWater: vi.fn(),
  showMainWindow: vi.fn(),
  snoozeReminder: vi.fn(),
}));

const mockedClearActiveReminder = vi.mocked(clearActiveReminder);
const mockedGetActiveReminder = vi.mocked(getActiveReminder);
const mockedLogBreak = vi.mocked(logBreak);
const mockedLogWater = vi.mocked(logWater);
const mockedSnoozeReminder = vi.mocked(snoozeReminder);

describe("ReminderWindow", () => {
  beforeEach(() => {
    mockedHide.mockReset();
    mockedHide.mockResolvedValue(undefined);
    mockedClearActiveReminder.mockResolvedValue(undefined);
    mockedGetActiveReminder.mockResolvedValue({
      type: "water",
      isTest: true,
    });
    mockedLogBreak.mockResolvedValue(undefined as never);
    mockedLogWater.mockResolvedValue(undefined as never);
    mockedSnoozeReminder.mockResolvedValue(undefined as never);
  });

  it("closes a test reminder without logging reminder actions", async () => {
    render(<ReminderWindow />);

    expect(await screen.findByText("测试喝水提醒")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "关闭测试提醒" }));

    await waitFor(() => {
      expect(mockedClearActiveReminder).toHaveBeenCalledTimes(1);
    });

    expect(mockedHide).toHaveBeenCalledTimes(1);
    expect(mockedLogWater).not.toHaveBeenCalled();
    expect(mockedLogBreak).not.toHaveBeenCalled();
    expect(mockedSnoozeReminder).not.toHaveBeenCalled();
  });
});
