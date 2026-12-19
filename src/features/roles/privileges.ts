import type { PrivilegeOp, TablePrivilegeOp } from "./types";

export const TABLE_PRIVILEGES = ["SELECT", "INSERT", "UPDATE", "DELETE", "REFERENCES", "TRIGGER"] as const;
export const SCHEMA_PRIVILEGES = ["USAGE", "CREATE"] as const;

export function remainingChanges<T>(changes: T[], results: { error: string | null }[]): T[] {
  return changes.filter((_, index) => results[index]?.error !== null);
}

type Change = PrivilegeOp | TablePrivilegeOp;

export function roleGrantKey(objectType: string, schema: string, name: string) {
  return JSON.stringify([objectType, schema, name]);
}

function rowKey(change: Change) {
  return "grantee" in change
    ? change.grantee
    : roleGrantKey(change.objectType, change.schema, change.name);
}

export function pendingByRow(changes: ReadonlyMap<string, Change>) {
  const rows = new Map<string, Map<string, string>>();
  for (const change of changes.values()) {
    const key = rowKey(change);
    const row = rows.get(key) ?? new Map<string, string>();
    row.set(change.privilege, change.op);
    rows.set(key, row);
  }
  return rows;
}

export function togglePrivilege<T extends Change>(changes: Map<string, T>, change: T, serverHas: boolean) {
  const key = JSON.stringify([rowKey(change), change.privilege]);
  const next = new Map(changes);
  if (serverHas === (change.op === "grant")) next.delete(key);
  else next.set(key, change);
  return next;
}

export function granteePrivileges(grants: { grantee: string; privileges: string[] }[], added: string[]) {
  const rows = new Map(grants.map(({ grantee, privileges }) => [grantee, privileges]));
  for (const name of added) {
    if (!rows.has(name)) rows.set(name, []);
  }
  return rows;
}
