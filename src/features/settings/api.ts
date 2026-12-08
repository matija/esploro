import { commands, type McpStatus } from "../../lib/bindings";
import { normalizeCommandError } from "../../lib/ipc";
import type { UiPreferences } from "./preferences";

export const settingsApi = {
  getMcpHistoryDegraded: () => normalizeCommandError(commands.getMcpHistoryDegraded()),
  retryMcpHistory: () => normalizeCommandError(commands.retryMcpHistory()),
  getMcpHistory: () => normalizeCommandError(commands.getMcpHistory()),
  clearMcpHistory: () => normalizeCommandError(commands.clearMcpHistory()),
  getMcpPolicy: () => normalizeCommandError(commands.getMcpPolicy()),
  setMcpEnabled: (enabled: boolean) => normalizeCommandError(commands.setMcpEnabled(enabled)),
  setMcpLocalLaunchEnabled: (enabled: boolean) => normalizeCommandError(commands.setMcpLocalLaunchEnabled(enabled)),
  setMcpGrants: (ids: string[]) => normalizeCommandError(commands.setMcpGrants(ids)),
  retryMcp: () => normalizeCommandError(commands.retryMcp()),
  replaceMcpToken: () => normalizeCommandError(commands.replaceMcpToken()),
  getMcpStatus: (): Promise<McpStatus> => normalizeCommandError(commands.getMcpStatus()),
  getMcpEndpoint: (): Promise<string> => normalizeCommandError(commands.getMcpEndpoint()),
  getMcpToken: (): Promise<string> => normalizeCommandError(commands.getMcpToken()),
  getMcpExecutablePath: () => normalizeCommandError(commands.getMcpExecutablePath()),
  getUiPreferences: (): Promise<unknown> =>
    normalizeCommandError(commands.getUiPreferences()),
  setUiPreferences: (preferences: UiPreferences): Promise<void> =>
    normalizeCommandError(commands.setUiPreferences(preferences)).then(() => undefined),
};
