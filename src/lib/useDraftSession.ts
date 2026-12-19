import { useState } from "react";
import { useAppStore } from "../store";

export function useDraftSession(connectionId: string | null, editing: boolean) {
  const profile = useAppStore((state) => state.profiles.find((item) => item.id === connectionId));
  const live = useAppStore((state) => connectionId ? state.activeSessions[connectionId] : undefined);
  const [draft, setDraft] = useState<{ connectionId: string | null; version?: string } | null>(null);
  if (editing && !draft) setDraft({ connectionId, version: profile?.updatedAt });
  if (!editing && draft) setDraft(null);

  const profileChanged = !!draft && (draft.connectionId !== connectionId || draft.version !== profile?.updatedAt);
  const message = profileChanged
    ? "The connection profile changed. Close this tab to discard the pending changes."
    : !live ? "No active session for this connection." : null;
  return { profile, profileChanged, message, sessionId: profileChanged ? "" : live ?? "" };
}
