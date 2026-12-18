import { useCallback, type RefObject } from "react";
import { defaultRangeExtractor, useVirtualizer, type Range } from "@tanstack/react-virtual";

export function useVirtualColumns(
  bodyRef: RefObject<HTMLDivElement | null>,
  columns: { index: number; width: number }[],
  gutterWidth = 0,
  pinnedPosition?: number,
) {
  const virtual = columns.length > 12;
  const getItemKey = useCallback((pos: number) => columns[pos].index, [columns]);
  const rangeExtractor = useCallback((range: Range) => {
    const positions = defaultRangeExtractor(range);
    if (pinnedPosition !== undefined) {
      if (pinnedPosition < positions[0]) positions.unshift(pinnedPosition);
      else if (pinnedPosition > positions[positions.length - 1]) positions.push(pinnedPosition);
    }
    return positions;
  }, [pinnedPosition]);

  const virtualizer = useVirtualizer({
    enabled: virtual,
    horizontal: true,
    count: columns.length,
    getScrollElement: () => bodyRef.current,
    estimateSize: (pos) => columns[pos].width,
    getItemKey,
    paddingStart: gutterWidth,
    overscan: 2,
    rangeExtractor,
  });

  if (!virtual) {
    return {
      visibleColumns: columns.map((col, position) => ({ ...col, position, marginLeft: 0 })),
      totalWidth: columns.reduce((sum, col) => sum + col.width, gutterWidth),
    };
  }

  const visibleColumns = virtualizer.getVirtualItems().map((item, i, items) => ({
    ...columns[item.index],
    position: item.index,
    marginLeft: item.start - (i === 0 ? gutterWidth : items[i - 1].end),
  }));

  return { visibleColumns, totalWidth: virtualizer.getTotalSize() };
}
