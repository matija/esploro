import { FileText, Table2, Eye, X } from "lucide-react";
import { useAppStore, type RecentObject } from "../../store";
import { cn } from "../../lib/utils";
import { ObjectName } from "../../components/ObjectName";

function objectIcon(type: RecentObject["type"]) {
  switch (type) {
    case "table":
      return <Table2 size={12} className="text-schema-table shrink-0" />;
    case "view":
      return <Eye size={12} className="text-schema-view shrink-0" />;
    case "query":
      return <FileText size={12} className="text-accent shrink-0" />;
  }
}

function formatAge(timestamp: number): string {
  const seconds = Math.floor((Date.now() - timestamp) / 1000);
  if (seconds < 60) return "just now";
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

function RecentRow({ item }: { item: RecentObject }) {
  const { addTab, activeSessions, profiles } = useAppStore();
  const liveSession = item.connectionId ? activeSessions[item.connectionId] : undefined;
  const disabled = item.type !== "query" && !liveSession;
  const connection = profiles.find((profile) => profile.id === item.connectionId);
  const label = disabled
    ? `${item.title} — ${connection ? `Connect to ${connection.displayName} first` : "Connection unavailable"}`
    : item.title;

  function handleClick() {
    if (item.type === "table" || item.type === "view") {
      if (!liveSession || !item.connectionId || !item.schema || !item.table || !item.database) return;
      addTab({
        type: "table",
        title: item.title,
        sessionId: liveSession,
        tableContext: {
          database: item.database,
          schema: item.schema,
          table: item.table,
          connectionId: item.connectionId,
          isView: item.type === "view",
        },
      });
    } else if (item.type === "query") {
      const sessionId = item.sessionId ?? Object.values(activeSessions)[0];
      addTab({
        type: "query",
        title: item.title,
        sessionId,
        queryContext: {
          sql: item.sql ?? "",
          savedQueryId: item.savedQueryId,
        },
      });
    }
  }

  return (
    <button
      type="button"
      disabled={disabled}
      title={label}
      aria-label={label}
      onClick={handleClick}
      className={cn(
        "group flex w-full items-center gap-2 rounded-[var(--radius-control)] px-2 py-1.5",
        "text-left transition-colors duration-[var(--motion-fast)]",
        "enabled:hover:bg-hover enabled:active:bg-pressed disabled:opacity-50",
      )}
    >
      {objectIcon(item.type)}
      <ObjectName name={item.title} className="pointer-events-none flex-1 text-[13px] text-label" />
      <span className="shrink-0 text-[11px] text-tertiary tabular-nums opacity-0 group-hover:opacity-100 transition-opacity duration-[var(--motion-fast)]">
        {formatAge(item.timestamp)}
      </span>
    </button>
  );
}

export function RecentObjectsSection() {
  const { recentObjects, clearRecentObjects } = useAppStore();

  return (
    <div className="flex flex-col gap-0.5 px-1">
      {recentObjects.map((item, i) => (
        <RecentRow key={`${item.title}-${item.timestamp}-${i}`} item={item} />
      ))}
      {recentObjects.length > 3 && (
        <button
          type="button"
          onClick={clearRecentObjects}
          className="flex items-center gap-1.5 px-2 py-1 mt-1 text-[12px] text-tertiary hover:text-secondary transition-colors duration-[var(--motion-fast)]"
        >
          <X size={10} />
          Clear recents
        </button>
      )}
    </div>
  );
}
