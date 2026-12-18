export function useVirtualizer({
  count,
  estimateSize,
  paddingStart = 0,
}: {
  count: number;
  estimateSize: (index: number) => number;
  paddingStart?: number;
}) {
  let end = paddingStart;
  const items = Array.from({ length: count }, (_, index) => {
    const start = end;
    const size = estimateSize(index);
    end += size;
    return { index, key: index, start, size, end };
  });

  return {
    getTotalSize: () => end,
    getVirtualItems: () => items,
    scrollToIndex: () => {},
  };
}
