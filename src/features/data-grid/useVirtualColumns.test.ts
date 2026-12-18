import { fireEvent, renderHook } from "@testing-library/react";
import { useVirtualColumns } from "./useVirtualColumns";

function viewport() {
  const current = document.createElement("div");
  Object.defineProperty(current, "offsetWidth", { value: 500 });
  return { current };
}

const columns = Array.from({ length: 128 }, (_, position) => ({
  index: 127 - position,
  width: 100,
}));

it("keeps a short grid in display order with the full gutter and column widths", () => {
  const body = viewport();
  const { result } = renderHook(() => useVirtualColumns(body, columns.slice(0, 8), 40));
  expect(result.current.totalWidth).toBe(840);
  expect(result.current.visibleColumns.map((col) => col.index)).toEqual([127, 126, 125, 124, 123, 122, 121, 120]);
});

it("windows wide grids and keeps the editor at its original offset across scroll and resize", () => {
  const body = viewport();
  const { result, rerender } = renderHook(
    ({ layout, pinned }) => useVirtualColumns(body, layout, 40, pinned),
    { initialProps: { layout: columns, pinned: 127 } },
  );

  function checkPositions(layout: typeof columns) {
    const visible = result.current.visibleColumns;
    expect(visible.length).toBeLessThan(12);
    let offset = 40;
    for (const col of visible) {
      offset += col.marginLeft;
      expect(col.index).toBe(127 - col.position);
      const expected = layout.slice(0, col.position).reduce((sum, item) => sum + item.width, 40);
      expect(offset).toBe(expected);
      offset += col.width;
    }
  }

  expect(result.current.totalWidth).toBe(12840);
  expect(result.current.visibleColumns.at(-1)?.position).toBe(127);
  checkPositions(columns);

  const resized = [{ index: 127, width: 165 }, ...columns.slice(1)];
  rerender({ layout: resized, pinned: 0 });
  body.current.scrollLeft = 12405;
  fireEvent.scroll(body.current);

  expect(result.current.totalWidth).toBe(12905);
  expect(result.current.visibleColumns[0].position).toBe(0);
  expect(result.current.visibleColumns.slice(-5).map((col) => col.position)).toEqual([123, 124, 125, 126, 127]);
  checkPositions(resized);
});
