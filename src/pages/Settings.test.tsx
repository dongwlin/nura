import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { triggerTestReminder } from "../services/reminderApi";
import { getSettings, updateSettings } from "../services/settingsApi";
import type { SettingsDto } from "../types/settings";
import SettingsPage from "./Settings";

vi.mock("../services/reminderApi", () => ({
  triggerTestReminder: vi.fn(),
}));

vi.mock("../services/settingsApi", () => ({
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
}));

const mockedTriggerTestReminder = vi.mocked(triggerTestReminder);
const mockedGetSettings = vi.mocked(getSettings);
const mockedUpdateSettings = vi.mocked(updateSettings);

const initialSettings: SettingsDto = {
  waterIntervalMinutes: 45,
  breakIntervalMinutes: 60,
  waterEnabled: true,
  breakEnabled: true,
  quietHoursEnabled: true,
  quietStartTime: "22:30",
  quietEndTime: "08:00",
  idlePauseEnabled: true,
  idleThresholdMinutes: 10,
  autoStartEnabled: false,
  reminderSoundEnabled: true,
  createdAt: "2026-03-19T07:00:00.000Z",
  updatedAt: "2026-03-19T07:30:00.000Z",
};

const savedSettings: SettingsDto = {
  ...initialSettings,
  waterIntervalMinutes: 50,
  updatedAt: "2026-03-19T08:10:00.000Z",
};

describe("SettingsPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockedGetSettings.mockResolvedValue(savedSettings);
    mockedGetSettings.mockResolvedValueOnce(initialSettings);
    mockedUpdateSettings.mockResolvedValue(savedSettings);
    mockedTriggerTestReminder.mockResolvedValue();
  });

  it("submits edited settings and syncs the saved result back into the form", async () => {
    render(<SettingsPage />);

    const waterCard = (await screen.findByText("喝水提醒")).closest("article");
    expect(waterCard).not.toBeNull();

    const waterIntervalInput = within(waterCard as HTMLElement).getByLabelText("提醒间隔") as HTMLInputElement;
    fireEvent.change(waterIntervalInput, { target: { value: "50" } });

    fireEvent.click(screen.getByRole("button", { name: "保存设置" }));

    await waitFor(() => {
      expect(mockedUpdateSettings).toHaveBeenCalledWith({
        waterIntervalMinutes: 50,
        breakIntervalMinutes: 60,
        waterEnabled: true,
        breakEnabled: true,
        quietHoursEnabled: true,
        quietStartTime: "22:30",
        quietEndTime: "08:00",
        idlePauseEnabled: true,
        idleThresholdMinutes: 10,
        autoStartEnabled: false,
        reminderSoundEnabled: true,
      });
    });

    expect(await screen.findByText("设置已保存，并已同步为系统当前状态。")).toBeInTheDocument();
    expect(waterIntervalInput.value).toBe("50");
  });

  it("submits reminder sound toggle changes", async () => {
    const silentSettings = {
      ...savedSettings,
      reminderSoundEnabled: false,
      updatedAt: "2026-03-19T08:20:00.000Z",
    };

    mockedGetSettings.mockResolvedValue(silentSettings);
    mockedGetSettings.mockResolvedValueOnce(initialSettings);
    mockedUpdateSettings.mockResolvedValue(silentSettings);

    render(<SettingsPage />);

    const soundToggle = (await screen.findByRole("switch", { name: "提醒声音" })) as HTMLInputElement;
    expect(soundToggle.checked).toBe(true);

    fireEvent.click(soundToggle);
    fireEvent.click(screen.getByRole("button", { name: "保存设置" }));

    await waitFor(() => {
      expect(mockedUpdateSettings).toHaveBeenCalledWith({
        waterIntervalMinutes: 45,
        breakIntervalMinutes: 60,
        waterEnabled: true,
        breakEnabled: true,
        quietHoursEnabled: true,
        quietStartTime: "22:30",
        quietEndTime: "08:00",
        idlePauseEnabled: true,
        idleThresholdMinutes: 10,
        autoStartEnabled: false,
        reminderSoundEnabled: false,
      });
    });

    expect(await screen.findByText("设置已保存，并已同步为系统当前状态。")).toBeInTheDocument();
  });

  it("triggers a test reminder from the settings page", async () => {
    render(<SettingsPage />);

    fireEvent.click(await screen.findByRole("button", { name: "测试提醒" }));

    await waitFor(() => {
      expect(mockedTriggerTestReminder).toHaveBeenCalledTimes(1);
    });

    expect(await screen.findByText("已触发一次测试提醒，将显示提醒窗口并播放提示音。")).toBeInTheDocument();
  });
});
