export interface SettingsDto {
  waterIntervalMinutes: number;
  breakIntervalMinutes: number;
  waterEnabled: boolean;
  breakEnabled: boolean;
  quietHoursEnabled: boolean;
  quietStartTime: string;
  quietEndTime: string;
  idlePauseEnabled: boolean;
  idleThresholdMinutes: number;
  autoStartEnabled: boolean;
  reminderSoundEnabled: boolean;
  createdAt: string;
  updatedAt: string;
}

export type UpdateSettingsInput = Omit<SettingsDto, "createdAt" | "updatedAt">;
