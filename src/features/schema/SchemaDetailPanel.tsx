import { useCallback, useEffect, useMemo, useReducer } from "react";
import { useQuery } from "@tanstack/react-query";
import { useDraftSession } from "../../lib/useDraftSession";
import { Layers, User, Plus } from "lucide-react";
import { useAppStore, type Tab } from "../../store";
import { useToast } from "../../components/Toast";
import { rolesApi } from "../roles/api";
import type { SchemaPrivilegeOp } from "../roles/types";
import { ApplyResultSummary } from "../roles/ApplyResultSummary";
import { PrivilegeRow } from "../roles/PrivilegeRow";
import {
  granteePrivileges,
  pendingByRow,
  remainingChanges,
  togglePrivilege,
  SCHEMA_PRIVILEGES,
} from "../roles/privileges";

type PrivsState = {
  pendingOps: Map<string, SchemaPrivilegeOp>;
  addedGrantees: string[];
  applying: boolean;
  applyResults: { sql: string; error: string | null }[] | null;
  showRolePicker: boolean;
  roleSearch: string;
};

type PrivsAction =
  | { type: "TOGGLE"; op: SchemaPrivilegeOp; serverHas: boolean }
  | { type: "ADD_GRANTEE"; name: string }
  | { type: "TOGGLE_PICKER" }
  | { type: "SET_SEARCH"; value: string }
  | { type: "APPLY_START" }
  | { type: "APPLY_DONE"; results: { sql: string; error: string | null }[] }
  | { type: "APPLY_END" }
  | { type: "DISCARD" }
  | { type: "CLOSE_RESULTS" };

function privsReducer(state: PrivsState, action: PrivsAction): PrivsState {
  switch (action.type) {
    case "TOGGLE":
      return { ...state, pendingOps: togglePrivilege(state.pendingOps, action.op, action.serverHas) };
    case "ADD_GRANTEE":
      return {
        ...state,
        addedGrantees: [...state.addedGrantees, action.name],
        showRolePicker: false,
        roleSearch: "",
      };
    case "TOGGLE_PICKER":
      return { ...state, showRolePicker: !state.showRolePicker };
    case "SET_SEARCH":
      return { ...state, roleSearch: action.value };
    case "APPLY_START":
      return { ...state, applying: true };
    case "APPLY_DONE": {
      const remaining = new Map(remainingChanges([...state.pendingOps], action.results));
      return {
        ...state,
        applyResults: action.results,
        pendingOps: remaining,
        addedGrantees: remaining.size === 0 ? [] : state.addedGrantees,
      };
    }
    case "APPLY_END":
      return { ...state, applying: false };
    case "DISCARD":
      return { ...state, pendingOps: new Map(), addedGrantees: [] };
    case "CLOSE_RESULTS":
      return { ...state, applyResults: null };
  }
}

export function SchemaDetailPanel({ tab }: { tab: Tab }) {
  const tabId = tab.id;
  const schemaName = tab.schemaContext?.schema ?? "";
  const { sessionId, message } = useDraftSession(tab.schemaContext?.connectionId ?? null, !!tab.isDirty);
  const { toast } = useToast();

  const {
    data: infoData,
    isLoading: infoLoading,
    isError: infoError,
    error: infoErr,
    refetch: refetchInfo,
  } = useQuery({
    queryKey: ["schema-privileges", sessionId, schemaName],
    queryFn: () => rolesApi.listSchemaPrivileges(sessionId, schemaName),
    enabled: !!sessionId,
    staleTime: 30_000,
  });

  const { data: allRolesData } = useQuery({
    queryKey: ["roles", sessionId],
    queryFn: () => rolesApi.listRoles(sessionId),
    enabled: !!sessionId,
    staleTime: 60_000,
  });

  const [state, dispatch] = useReducer(privsReducer, {
    pendingOps: new Map<string, SchemaPrivilegeOp>(),
    addedGrantees: [] as string[],
    applying: false,
    applyResults: null as { sql: string; error: string | null }[] | null,
    showRolePicker: false,
    roleSearch: "",
  });
  const { pendingOps, addedGrantees, applying, applyResults, showRolePicker, roleSearch } = state;

  const grants = useMemo(
    () => granteePrivileges(infoData?.grantees ?? [], addedGrantees),
    [infoData?.grantees, addedGrantees],
  );
  const pending = useMemo(() => pendingByRow(pendingOps), [pendingOps]);
  const handleToggle = useCallback((op: SchemaPrivilegeOp, serverHas: boolean) => {
    dispatch({ type: "TOGGLE", op, serverHas });
  }, []);

  async function handleApply() {
    const ops = Array.from(pendingOps.values());
    if (ops.length === 0) return;
    dispatch({ type: "APPLY_START" });
    try {
      const results = await rolesApi.manageSchemaPrivileges(sessionId, schemaName, ops);
      dispatch({ type: "APPLY_DONE", results });
      await refetchInfo();
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), "error");
    } finally {
      dispatch({ type: "APPLY_END" });
    }
  }

  useEffect(() => useAppStore.getState().setTabDirty(tabId, pendingOps.size > 0), [tabId, pendingOps.size]);

  if (!tab.schemaContext) return null;
  if (message) {
    return <div role="status" className="flex items-center justify-center h-full text-[13px] text-tertiary">{message}</div>;
  }
  if (infoLoading) {
    return <div className="p-5 text-[13px] text-tertiary">Loading privileges…</div>;
  }
  if (infoError) {
    return (
      <div className="p-5 text-[13px] text-query-failed">
        {infoErr instanceof Error ? infoErr.message : "Failed to load privileges"}
      </div>
    );
  }

  const availableRoles = showRolePicker
    ? (allRolesData ?? []).filter(
        (r) => !grants.has(r.name) && r.name.toLowerCase().includes(roleSearch.toLowerCase()),
      )
    : [];

  const isDirty = pendingOps.size > 0;

  return (
    <div inert={applying} className="flex flex-col h-full overflow-hidden">
      <div className="flex items-center gap-3 px-4 py-3 border-b border-separator shrink-0">
        <div className="flex items-center justify-center w-7 h-7 rounded-full bg-accent/10">
          <Layers size={14} className="text-accent" />
        </div>
        <div className="min-w-0">
          <div className="text-[14px] font-semibold text-label truncate">{schemaName}</div>
          <div className="text-[12px] text-tertiary">
            {infoData ? `owner: ${infoData.owner}` : "schema"}
          </div>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-4">
        <div className="flex items-center justify-between mb-3">
          <span className="text-[11px] uppercase tracking-wide text-tertiary font-medium">Grantees</span>
          <button
            type="button"
            onClick={() => dispatch({ type: "TOGGLE_PICKER" })}
            className="flex items-center gap-1 text-[12px] text-accent hover:text-accent/80 transition-colors"
          >
            <Plus size={12} /> Add grantee
          </button>
        </div>

        {showRolePicker && (
          <div className="mb-3 p-2 bg-control rounded border border-separator">
            <input
              aria-label="Search roles to add as grantee"
              ref={(el) => { el?.focus(); }}
              value={roleSearch}
              onChange={(e) => dispatch({ type: "SET_SEARCH", value: e.target.value })}
              placeholder="Search roles…"
              className="w-full px-2 py-1 text-[12px] bg-transparent outline-none"
            />
            <div className="max-h-32 overflow-y-auto mt-1">
              {availableRoles.length === 0 ? (
                <div className="px-2 py-1 text-[12px] text-tertiary">No roles available</div>
              ) : (
                availableRoles.map((r) => (
                  <button
                    key={r.name}
                    type="button"
                    onClick={() => {
                      dispatch({ type: "ADD_GRANTEE", name: r.name });
                    }}
                    className="flex w-full items-center gap-2 px-2 py-1 text-[12px] text-label rounded hover:bg-hover transition-colors"
                  >
                    <User size={11} className="text-tertiary" />
                    {r.name}
                  </button>
                ))
              )}
            </div>
          </div>
        )}

        {grants.size === 0 ? (
          <div className="text-[13px] text-tertiary">No privileges granted on this schema.</div>
        ) : (
          <table className="w-full text-[12px]">
            <thead>
              <tr className="border-b border-separator">
                <th className="text-left py-1 pr-3 text-tertiary font-medium">Role</th>
                {SCHEMA_PRIVILEGES.map((p) => (
                  <th key={p} className="text-center py-1 px-2 text-tertiary font-medium w-20">{p}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {[...grants].map(([grantee, privileges]) => (
                <PrivilegeRow
                  key={grantee}
                  objectType="schema"
                  grantee={grantee}
                  privileges={privileges}
                  pending={pending.get(grantee)}
                  onToggle={handleToggle}
                />
              ))}
            </tbody>
          </table>
        )}
      </div>

      {isDirty && (
        <div className="shrink-0 flex items-center gap-2 px-4 py-2 border-t border-separator bg-content">
          <button
            type="button"
            onClick={() => dispatch({ type: "DISCARD" })}
            className="px-3 py-1.5 rounded text-[13px] text-secondary hover:bg-hover hover:text-label transition-colors"
          >
            Discard
          </button>
          <button
            type="button"
            onClick={handleApply}
            disabled={applying}
            className="px-3 py-1.5 rounded text-[13px] bg-accent text-inverse hover:bg-accent/90 disabled:opacity-50 transition-colors"
          >
            {applying ? "Applying…" : `Apply (${pendingOps.size} change${pendingOps.size > 1 ? "s" : ""})`}
          </button>
        </div>
      )}

      {applyResults && (
        <ApplyResultSummary results={applyResults} onClose={() => dispatch({ type: "CLOSE_RESULTS" })} />
      )}
    </div>
  );
}
