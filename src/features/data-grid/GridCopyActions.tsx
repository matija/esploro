import { cellToString, type CellValue } from "../table-viewer/types";

export function GridCopyActions({
  rowData,
  columns,
  cellValue,
  colName,
  onClose,
  compactNullBadge = false,
}: {
  rowData: CellValue[];
  columns: readonly { name: string }[];
  cellValue: string | null;
  colName: string;
  onClose: () => void;
  compactNullBadge?: boolean;
}) {
  const copyValue = () => {
    navigator.clipboard.writeText(cellValue ?? "");
    onClose();
  };

  const copyColName = () => {
    navigator.clipboard.writeText(colName);
    onClose();
  };

  const copyJson = () => {
    const obj: Record<string, string | null> = {};
    columns.forEach((c, i) => {
      obj[c.name] = cellToString(rowData[i] ?? { t: "null" });
    });
    navigator.clipboard.writeText(JSON.stringify(obj));
    onClose();
  };

  const copyCsv = () => {
    const csv = rowData
      .map((cell) => {
        const v = cellToString(cell);
        if (v === null) return "";
        if (v.includes(",") || v.includes('"') || v.includes("\n")) {
          return `"${v.replace(/"/g, '""')}"`;
        }
        return v;
      })
      .join(",");
    navigator.clipboard.writeText(csv);
    onClose();
  };

  return (
    <>
      <button
        type="button"
        onClick={copyValue}
        className="flex w-full items-center gap-2 px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
      >
        <span className="font-medium">Copy Value</span>
        {cellValue === null && (
          <span className={`ml-auto font-mono ${compactNullBadge ? "text-[9px]" : "text-[10px]"} text-tertiary bg-control px-1 rounded border border-separator/50`}>
            NULL
          </span>
        )}
      </button>
      <button
        type="button"
        onClick={copyColName}
        className="flex w-full items-center px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
      >
        Copy Column Name
        <span className="ml-auto font-mono text-tertiary text-[11px] pl-2 truncate max-w-[100px]">
          {colName}
        </span>
      </button>
      <div className="my-1 border-t border-separator" />
      <button
        type="button"
        onClick={copyJson}
        className="flex w-full items-center px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
      >
        Copy Row as JSON
      </button>
      <button
        type="button"
        onClick={copyCsv}
        className="flex w-full items-center px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors text-left"
      >
        Copy Row as CSV
      </button>
    </>
  );
}
