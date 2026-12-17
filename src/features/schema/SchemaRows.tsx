import { useCallback, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { defaultRangeExtractor, useVirtualizer } from "@tanstack/react-virtual";
import type { TreeNode } from "./types";

export type FlatItem = { key: string; node: TreeNode };

interface Props {
  items: FlatItem[];
  focusedIndex: number;
  children: (item: FlatItem) => ReactNode;
}

function estimateRowHeight(node: TreeNode) {
  switch (node.kind) {
    case "loading": return 39;
    case "error": return 26.5;
    case "group":
    case "column": return 22.5;
    default: return 25.5;
  }
}

export function SchemaRows({ items, focusedIndex, children }: Props) {
  const rows = useRef<HTMLDivElement>(null);
  const [scrollMargin, setScrollMargin] = useState(0);
  const virtual = items.length > 80;
  const getScrollElement = () => rows.current?.closest<HTMLElement>("[data-sidebar-scroll]") ?? null;

  useLayoutEffect(() => {
    const list = rows.current;
    const sidebar = getScrollElement();
    if (!virtual || !list || !sidebar) return;
    const update = () => {
      setScrollMargin(list.getBoundingClientRect().top - sidebar.getBoundingClientRect().top + sidebar.scrollTop);
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(list.closest('[role="listbox"]') ?? list);
    return () => observer.disconnect();
  }, [virtual]);

  const virtualizer = useVirtualizer({
    enabled: virtual,
    count: items.length,
    getScrollElement,
    initialRect: { width: 0, height: window.innerHeight },
    initialOffset: () => getScrollElement()?.scrollTop ?? 0,
    scrollMargin,
    getItemKey: useCallback((i: number) => items[i].key, [items]),
    measureElement: (row) => row.getBoundingClientRect().height,
    estimateSize: (i) => estimateRowHeight(items[i].node),
    overscan: 10,
    rangeExtractor: (range) => {
      const indexes = defaultRangeExtractor(range);
      if (focusedIndex >= 0 && focusedIndex < indexes[0]) indexes.unshift(focusedIndex);
      if (focusedIndex > indexes[indexes.length - 1]) indexes.push(focusedIndex);
      return indexes;
    },
  });

  useLayoutEffect(() => {
    if (focusedIndex >= 0) {
      rows.current?.querySelector(`[data-index="${focusedIndex}"]`)?.scrollIntoView({ block: "nearest" });
    }
  }, [focusedIndex]);

  return (
    <div ref={rows} style={virtual ? { position: "relative", height: virtualizer.getTotalSize() } : undefined}>
      {virtual ? virtualizer.getVirtualItems().map(({ key, index, start }) => (
        <div
          key={key}
          data-index={index}
          ref={virtualizer.measureElement}
          style={{ position: "absolute", top: start - scrollMargin, width: "100%" }}
        >
          {children(items[index])}
        </div>
      )) : items.map((item, index) => (
        <div key={item.key} data-index={index}>{children(item)}</div>
      ))}
    </div>
  );
}
