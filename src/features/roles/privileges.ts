export const TABLE_PRIVILEGES = ["SELECT", "INSERT", "UPDATE", "DELETE", "REFERENCES", "TRIGGER"] as const;
export const SCHEMA_PRIVILEGES = ["USAGE", "CREATE"] as const;

export function remainingChanges<T>(changes: T[], results: { error: string | null }[]): T[] {
  return changes.filter((_, index) => results[index]?.error !== null);
}
