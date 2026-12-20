import { useCallback, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { User } from "lucide-react";
import { cn } from "../../lib/utils";
import type { RoleSummary } from "./types";

interface Props {
  open: boolean;
  label: string;
  roles: Pick<RoleSummary, "name">[] | undefined;
  excluded: { has(name: string): boolean };
  onSelect: (name: string) => void;
  className: string;
  listClassName?: string;
}

export function RolePicker({ open, label, roles, excluded, onSelect, className, listClassName }: Props) {
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const matches = useMemo(() => {
    if (!open || !roles) return [];
    const search = query.toLowerCase();
    return roles.filter(({ name }) =>
      !excluded.has(name) && (!search || name.toLowerCase().includes(search)),
    );
  }, [open, roles, excluded, query]);

  const virtualizer = useVirtualizer({
    enabled: open,
    count: matches.length,
    getScrollElement: () => list.current,
    getItemKey: useCallback((index: number) => matches[index].name, [matches]),
    estimateSize: () => 26,
    initialRect: { width: 0, height: 144 },
    overscan: 4,
  });

  if (!open) return null;

  return (
    <div className={cn("p-2 bg-control rounded border border-separator", className)}>
      <input
        autoFocus
        aria-label={label}
        value={query}
        onChange={(e) => {
          if (list.current) list.current.scrollTop = 0;
          setQuery(e.target.value);
        }}
        placeholder="Search roles…"
        className="w-full px-2 py-1 text-[12px] bg-transparent outline-none"
      />
      <div ref={list} className={cn("max-h-32 overflow-y-auto mt-1", listClassName)}>
        {matches.length === 0 ? (
          <div className="px-2 py-1 text-[12px] text-tertiary">No roles available</div>
        ) : (
          <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map(({ index, start }) => {
              const { name } = matches[index];
              return (
                <li
                  key={name}
                  ref={virtualizer.measureElement}
                  data-index={index}
                  aria-posinset={index + 1}
                  aria-setsize={matches.length}
                  className="absolute w-full"
                  style={{ top: start }}
                >
                  <button
                    type="button"
                    onClick={() => {
                      onSelect(name);
                      setQuery("");
                    }}
                    className="flex w-full items-center gap-2 px-2 py-1 text-[12px] text-label rounded hover:bg-hover transition-colors"
                  >
                    <User size={11} className="text-tertiary" />
                    {name}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
