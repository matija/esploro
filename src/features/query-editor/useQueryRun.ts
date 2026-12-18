import { useCallback, useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useToast } from "../../components/Toast";
import { withSessionRetry } from "../../lib/sessionRetry";
import { useAppStore } from "../../store";
import { queryEditorApi } from "./api";
import type { QueryError, QueryResult } from "./types";

type Run =
  | { phase: "idle" | "pending" }
  | { phase: "complete"; results: QueryResult[]; error: QueryError | null; feedback: boolean };

export function useQueryRun(tabId: string, connectionId: string | null) {
  const [run, setRun] = useState<Run>({ phase: "idle" });
  const { toast } = useToast();
  const client = useQueryClient();

  useEffect(() => {
    if (run.phase !== "complete" || !run.feedback) return;
    const timer = setTimeout(() => {
      setRun((current) => current === run ? { ...run, feedback: false } : current);
    }, 1500);
    return () => clearTimeout(timer);
  }, [run]);

  const handleRun = useCallback(async (sql: string) => {
    const store = useAppStore.getState();
    if (!connectionId || !store.activeSessions[connectionId]) return;
    const tab = store.tabs.find((item) => item.id === tabId);
    if (!tab || tab.isLoading) return;

    store.setTabLoading(tabId, true);
    store.setTabError(tabId, false);
    setRun({ phase: "pending" });
    try {
      const { results, sessionId } = await withSessionRetry(connectionId, async (id) => ({
        results: await queryEditorApi.executeSql(id, sql),
        sessionId: id,
      }), toast);
      const error = results.find((result) => result.error)?.error ?? null;
      setRun({ phase: "complete", results, error, feedback: true });
      store.setTabError(tabId, !!error);
      const durationMs = results.reduce((sum, result) => sum + result.executionMs, 0);
      const rowCount = results.reduce((sum, result) => sum + result.rows.length, 0);
      store.setLastAction({
        label: error ? "Query error" : "Query executed",
        durationMs,
        rowCount,
        timestamp: Date.now(),
      });
      for (const key of ["schemas", "objects", "columns", "roles"]) {
        void client.invalidateQueries({ queryKey: [key, sessionId] });
      }
      if (error) {
        toast(`Query error: ${error.message}`, "error");
      } else {
        toast(`Query completed — ${rowCount.toLocaleString()} row${rowCount === 1 ? "" : "s"} — ${durationMs.toLocaleString()}ms`, "success");
      }
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause);
      setRun({ phase: "complete", results: [], error: { message, position: null, code: null }, feedback: true });
      store.setTabError(tabId, true);
      toast(`Query failed: ${message}`, "error");
    } finally {
      store.setTabLoading(tabId, false);
    }
  }, [client, connectionId, tabId, toast]);

  return {
    handleRun,
    results: run.phase === "complete" ? run.results : [],
    error: run.phase === "complete" ? run.error : null,
    showResultPane: run.phase !== "idle",
    runState: run.phase === "complete" ? (run.feedback ? (run.error ? "error" : "success") : "idle") : run.phase,
  } as const;
}
