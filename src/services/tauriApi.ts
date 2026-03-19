import { invoke } from "@tauri-apps/api/core";

export type TauriCommandArgs = Record<string, unknown>;

export function invokeTauriCommand<T>(command: string, args?: TauriCommandArgs) {
  return invoke<T>(command, args);
}
