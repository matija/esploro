import { useCallback, useEffect, useState, useMemo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useToast } from "../../components/Toast";
import { rolesApi } from "../roles/api";
import type { TablePrivilegeOp } from "../roles/types";
import { ApplyResultSummary } from "../roles/ApplyResultSummary";
import { RolePicker } from "../roles/RolePicker";
import { PrivilegeRow } from "../roles/PrivilegeRow";
import {
  granteePrivileges,
  pendingByRow,
  remainingChanges,
  togglePrivilege,
  TABLE_PRIVILEGES,
} from "../roles/privileges";

export function TablePrivilegesTab({
  onDirty,
  sessionId,
  schema,
  table,
}: {
  onDirty: (dirty: boolean) => void;
  sessionId: string;
  schema: string;
  table: string;
}) {
  const { toast } = useToast();
  const queryClient = useQueryClient();

  const {
    data: granteesData,
    isLoading: granteesLoading,
    isError: granteesError,
    error: granteesErr,
  } = useQuery({
    queryKey: ["table-privileges", sessionId, schema, table],
    queryFn: () => rolesApi.listTablePrivileges(sessionId, schema, table),
    enabled: !!sessionId,
  });

  const { data: allRolesData } = useQuery({
    queryKey: ["roles", sessionId],
    queryFn: () => rolesApi.listRoles(sessionId),
    staleTime: 5 * 60 * 1000,
    enabled: !!sessionId,
  });

  const [pendingOps, setPendingOps] = useState<Map<string, TablePrivilegeOp>>(new Map());
  const [addedGrantees, setAddedGrantees] = useState<string[]>([]);
  const [applying, setApplying] = useState(false);
  const [applyResults, setApplyResults] = useState<{ sql: string; error: string | null }[] | null>(null);
  const [showAddGrantee, setShowAddGrantee] = useState(false);

  const grants = useMemo(
    () => granteePrivileges(granteesData ?? [], addedGrantees),
    [granteesData, addedGrantees],
  );
  const allGrantees = useMemo(() => [...grants.keys()].sort(), [grants]);
  const pending = useMemo(() => pendingByRow(pendingOps), [pendingOps]);
  const handleToggle = useCallback((op: TablePrivilegeOp, serverHas: boolean) => {
    setPendingOps((prev) => togglePrivilege(prev, op, serverHas));
  }, []);

  function addGrantee(grantee: string) {
    if (!grants.has(grantee)) {
      setAddedGrantees((prev) => [...prev, grantee]);
    }
    setShowAddGrantee(false);
  }

  const isDirty = pendingOps.size > 0;
  useEffect(() => onDirty(isDirty), [isDirty, onDirty]);

  async function handleApply() {
    const ops = Array.from(pendingOps.values());
    if (ops.length === 0) return;
    setApplying(true);
    try {
      const results = await rolesApi.manageTablePrivileges(sessionId, schema, table, ops);
      setApplyResults(results);
      setPendingOps(new Map(remainingChanges([...pendingOps], results)));
      await queryClient.invalidateQueries({ queryKey: ["table-privileges", sessionId, schema, table] });
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), "error");
    } finally {
      setApplying(false);
    }
  }

  if (granteesLoading) {
    return <div className="p-5 text-[13px] text-tertiary">Loading privileges…</div>;
  }
  if (granteesError) {
    return (
      <div className="p-5 text-[13px] text-query-failed">
        {granteesErr instanceof Error
          ? granteesErr.message
          : "Failed to load privileges"}
      </div>
    );
  }

  return (
    <div inert={applying} className="flex flex-col h-full overflow-hidden">
      <div className="flex-1 overflow-auto p-4">
        {/* Add grantee button */}
        <div className="flex items-center justify-between mb-3">
          <span className="text-[11px] uppercase tracking-wide text-tertiary font-medium">
            Grantees ({allGrantees.length})
          </span>
          <button
            type="button"
            onClick={() => setShowAddGrantee((v) => !v)}
            className="flex items-center gap-1 text-[12px] text-accent hover:text-accent/80 transition-colors"
          >
            <Plus size={12} /> Add grantee
          </button>
        </div>

        <RolePicker
          open={showAddGrantee}
          label="Search roles to add as grantee"
          roles={allRolesData}
          excluded={grants}
          onSelect={addGrantee}
          className="mb-3"
          listClassName="max-h-36"
        />

        {/* Privilege grid */}
        {allGrantees.length === 0 ? (
          <div className="text-[13px] text-tertiary">
            No privileges granted on{" "}
            <span className="font-mono text-label">
              {schema}.{table}
            </span>
            .
          </div>
        ) : (
          <table className="w-full text-[12px]">
            <thead>
              <tr className="border-b border-separator">
                <th className="text-left py-1 pr-4 text-tertiary font-medium">Grantee</th>
                {TABLE_PRIVILEGES.map((p) => (
                  <th key={p} className="text-center py-1 px-1 text-tertiary font-medium text-[11px] w-14">
                    {p}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {allGrantees.map((grantee) => (
                <PrivilegeRow
                  key={grantee}
                  objectType="table"
                  grantee={grantee}
                  privileges={grants.get(grantee)!}
                  pending={pending.get(grantee)}
                  onToggle={handleToggle}
                />
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Apply bar */}
      {isDirty && (
        <div className="shrink-0 flex items-center gap-2 px-4 py-2 border-t border-separator bg-content">
          <button
            type="button"
            onClick={() => { setPendingOps(new Map()); setAddedGrantees([]); }}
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
            {applying
              ? "Applying…"
              : `Apply (${pendingOps.size} change${pendingOps.size !== 1 ? "s" : ""})`}
          </button>
        </div>
      )}

      {applyResults && (
        <ApplyResultSummary results={applyResults} onClose={() => setApplyResults(null)} />
      )}
    </div>
  );
}
