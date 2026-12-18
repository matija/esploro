import { create } from "zustand";
import { connectionsApi } from "../features/connections/api";
import { useAppStore } from "../store";
import { isSessionNotFound } from "./ipc";

type Toast = (message: string, variant: "success" | "error") => void;
type Transition =
  | { phase: "connecting" | "recovering"; attempt: Promise<string> }
  | { phase: "closing" };

export const useSessionTransitions = create<Record<string, Transition | undefined>>(() => ({}));

function finish(id: string) {
  const next = { ...useSessionTransitions.getState() };
  delete next[id];
  useSessionTransitions.setState(next, true);
}

function active(id: string) {
  return useAppStore.getState().activeSessions[id];
}

function connect(id: string, previous?: string, toast?: Toast): Promise<string> {
  const pending = useSessionTransitions.getState()[id];
  if (pending?.phase === "closing") return Promise.reject(new Error("Session is closing"));
  if (pending) return pending.attempt;
  if (!previous && active(id)) return Promise.resolve(active(id));

  const name = useAppStore.getState().profiles.find((profile) => profile.id === id)?.displayName ?? id;
  const attempt = connectionsApi.connect(id).then(
    async (sessionId) => {
      if (active(id) !== previous || useSessionTransitions.getState()[id]?.phase === "closing") {
        if (active(id) !== sessionId) await connectionsApi.disconnect(sessionId);
        throw new Error("Session changed while connecting");
      }
      useAppStore.getState().connectSession(id, sessionId);
      if (previous) toast?.(`Reconnected to ${name}`, "success");
      return sessionId;
    },
    (error) => {
      if (!previous || active(id) !== previous || useSessionTransitions.getState()[id]?.phase === "closing") throw error;
      useAppStore.getState().disconnectSession(id);
      const reason = error instanceof Error ? error.message : String(error);
      const message = `Could not reconnect to ${name}: ${reason}`;
      toast?.(message, "error");
      throw new Error(message);
    },
  ).finally(() => {
    if (useSessionTransitions.getState()[id]?.phase !== "closing") finish(id);
  });
  useSessionTransitions.setState({ [id]: { phase: previous ? "recovering" : "connecting", attempt } });
  return attempt;
}

export function openSession(id: string) {
  return connect(id);
}

export async function closeSession(id: string, changeProfile?: () => Promise<void>) {
  const pending = useSessionTransitions.getState()[id];
  if (pending?.phase === "closing") throw new Error("Session is already closing");
  useSessionTransitions.setState({ [id]: { phase: "closing" } });
  try {
    await pending?.attempt.catch(() => undefined);
    const sessionId = active(id);
    if (changeProfile) await changeProfile();
    else if (sessionId) await connectionsApi.disconnect(sessionId);
    if (active(id) === sessionId) useAppStore.getState().disconnectSession(id);
  } finally {
    finish(id);
  }
}

export async function withSessionRetry<T>(
  id: string,
  fn: (sessionId: string) => Promise<T>,
  toast?: Toast,
): Promise<T> {
  const sessionId = active(id);
  if (!sessionId || useSessionTransitions.getState()[id]?.phase === "closing") {
    throw new Error("No active session");
  }
  try {
    return await fn(sessionId);
  } catch (error) {
    if (!isSessionNotFound(error) || active(id) !== sessionId) throw error;
    const next = await connect(id, sessionId, toast);
    if (active(id) !== next || useSessionTransitions.getState()[id]?.phase === "closing") {
      throw new Error("Session changed while reconnecting");
    }
    try {
      return await fn(next);
    } catch (retryError) {
      if (isSessionNotFound(retryError) && active(id) === next) useAppStore.getState().disconnectSession(id);
      throw retryError;
    }
  }
}
