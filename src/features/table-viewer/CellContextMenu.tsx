import { GridCopyActions } from "../data-grid/GridCopyActions";
import { useMenuDismiss } from "../../lib/useMenuDismiss";
import { createPortal } from "react-dom";
import { Copy, Filter, Trash2 } from "lucide-react";
import type { CellValue, ResultColumn } from "./types";
import { cellToString } from "./types";
import { useClampedMenuPosition } from "./useClampedMenuPosition";

export function CellContextMenu({
  rowData,
  columns,
  colIdx,
  x,
  y,
  rowIdx,
  onClose,
  onFilterByValue,
  onDeleteRow,
  onDuplicateRow,
  canDelete,
}: {
  rowData: CellValue[];
  columns: ResultColumn[];
  colIdx: number;
  x: number;
  y: number;
  rowIdx: number;
  onClose: () => void;
  onFilterByValue: (colName: string, value: string | null) => void;
  onDeleteRow: () => void;
  onDuplicateRow: (rowIdx: number) => void;
  canDelete: boolean;
}) {
  const { ref: menuRef, pos } = useClampedMenuPosition(x, y);

  useMenuDismiss(onClose);

  const rawCell = rowData[colIdx] ?? { t: "null" as const };
  const cellValue = cellToString(rawCell);
  const colName = columns[colIdx]?.name ?? "";

  const filterByValue = () => {
    onFilterByValue(colName, cellValue);
    onClose();
  };

  const deleteRow = () => {
    if (!canDelete) return;
    onDeleteRow();
    onClose();
  };

  const duplicateRow = () => {
    onDuplicateRow(rowIdx);
    onClose();
  };

  return createPortal(
    <div
      ref={menuRef}
      className="fixed z-50 min-w-[200px] rounded-[var(--radius-popover)] border border-separator bg-raised shadow-[var(--shadow-popover)] py-1"
      style={{ left: pos.left, top: pos.top }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      <GridCopyActions
        rowData={rowData}
        columns={columns}
        cellValue={cellValue}
        colName={colName}
        onClose={onClose}
      />
      <div className="my-1 border-t border-separator" />
      {cellValue !== null ? (
        <button
          type="button"
          onClick={filterByValue}
          className="flex w-full items-center gap-2 px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
        >
          <Filter size={10} className="text-secondary shrink-0" />
          <span>Filter by this value</span>
          <span className="ml-auto font-mono text-tertiary text-[11px] truncate max-w-[80px]">
            {cellValue.length > 20 ? cellValue.slice(0, 20) + "…" : cellValue}
          </span>
        </button>
      ) : (
        <button
          type="button"
          onClick={filterByValue}
          className="flex w-full items-center gap-2 px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
        >
          <Filter size={10} className="text-secondary shrink-0" />
          Filter: IS NULL
        </button>
      )}
      <div className="my-1 border-t border-separator" />
      <button
        type="button"
        onClick={duplicateRow}
        className="flex w-full items-center gap-2 px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
      >
        <Copy size={10} className="text-secondary shrink-0" />
        <span>Duplicate row</span>
      </button>
      <button
        type="button"
        onClick={deleteRow}
        disabled={!canDelete}
        title={canDelete ? undefined : "Cannot delete: no primary key or ctid"}
        className="flex w-full items-center gap-2 px-3 py-1.5 text-xs text-query-failed hover:bg-hover transition-colors text-left disabled:opacity-40 disabled:cursor-not-allowed disabled:hover:bg-transparent"
      >
        <Trash2 size={10} className="shrink-0" />
        <span>Delete row…</span>
      </button>
    </div>,
    document.body,
  );
}
