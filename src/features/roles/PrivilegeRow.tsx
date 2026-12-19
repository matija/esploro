import { memo } from "react";
import { CheckSquare, Square, User } from "lucide-react";
import { cn } from "../../lib/utils";
import { SCHEMA_PRIVILEGES, TABLE_PRIVILEGES } from "./privileges";
import type { PrivilegeOp, TablePrivilegeOp } from "./types";

type Props = {
  objectType: "schema" | "table";
  privileges: string[];
  pending?: ReadonlyMap<string, string>;
} & (
  | { schema: string; name: string; onToggle: (op: PrivilegeOp, serverHas: boolean) => void }
  | { grantee: string; onToggle: (op: TablePrivilegeOp, serverHas: boolean) => void }
);

export const PrivilegeRow = memo(function PrivilegeRow(props: Props) {
  const { objectType, privileges, pending } = props;
  const isTable = objectType === "table";
  const name = "grantee" in props ? props.grantee : props.name;
  const label = "grantee" in props
    ? `for ${name}`
    : isTable ? `on table ${props.schema}.${name}` : `on schema ${name}`;
  const showUser = isTable && "grantee" in props;
  const size = showUser || (!isTable && "schema" in props) ? 14 : 13;

  return (
    <tr className="border-b border-separator/40 hover:bg-hover">
      {showUser ? (
        <td className="py-1.5 pr-4">
          <div className="flex items-center gap-1.5">
            <User size={11} className="text-tertiary shrink-0" />
            <span className="text-label font-mono">{name}</span>
          </div>
        </td>
      ) : (
        <td className="py-1.5 pr-3 text-label font-mono">{name}</td>
      )}
      {(isTable ? TABLE_PRIVILEGES : SCHEMA_PRIVILEGES).map((privilege) => {
        const serverHas = privileges.includes(privilege);
        const change = pending?.get(privilege);
        const checked = change ? change === "grant" : serverHas;
        function toggle() {
          const op = checked ? "revoke" : "grant";
          if ("grantee" in props) {
            props.onToggle({ op, grantee: name, privilege }, serverHas);
          } else {
            props.onToggle({ op, objectType, schema: props.schema, name, privilege }, serverHas);
          }
        }
        return (
          <td key={privilege} className={isTable ? "text-center py-1.5 px-1" : "text-center py-1.5 px-2"}>
            <button
              type="button"
              aria-label={`${privilege} ${label}`}
              aria-pressed={checked}
              onClick={toggle}
              className={cn(
                "transition-colors",
                checked ? "text-accent" : "text-tertiary/40",
                change && "ring-1 ring-warning rounded",
              )}
            >
              {checked ? <CheckSquare size={size} /> : <Square size={size} />}
            </button>
          </td>
        );
      })}
    </tr>
  );
});
