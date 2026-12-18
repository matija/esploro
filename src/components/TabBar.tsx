import { useState, useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { X, Loader2, Database, Terminal, Settings, AlertCircle, User, Layers } from "lucide-react";
import { useAppStore, type Tab } from "../store";
import { cn, truncateSmart } from "../lib/utils";
import { useConfirm } from "./ConfirmDialog";
import { useMenuDismiss } from "../lib/useMenuDismiss";

type ContextMenuState = { tabId: string; x: number; y: number };

const menuItemClass =
  "flex w-full items-center px-3 py-1.5 text-xs text-label hover:bg-hover transition-colors duration-[var(--motion-fast)] text-left disabled:opacity-40 disabled:cursor-not-allowed";

type CloseRequest = (tabs: Tab[]) => void;

function TabContextMenu({
  menu,
  tab,
  tabs,
  requestClose,
  onClose,
}: {
  menu: ContextMenuState;
  tab: Tab;
  tabs: Tab[];
  requestClose: CloseRequest;
  onClose: () => void;
}) {
  useMenuDismiss(onClose);

  const tabIdx = tabs.findIndex((t) => t.id === tab.id);
  const hasOthers = tabs.some((t) => t.id !== tab.id);
  const hasRight = tabIdx >= 0 && tabIdx < tabs.length - 1;

  return createPortal(
    <div
      className="fixed z-50 min-w-[180px] rounded-[var(--radius-popover)] border border-separator bg-raised shadow-[var(--shadow-popover)] py-1"
      style={{ left: menu.x, top: menu.y }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        onClick={() => {
          onClose();
          requestClose([tab]);
        }}
        className={menuItemClass}
      >
        Close Tab
      </button>
      <button
        type="button"
        onClick={() => {
          requestClose(tabs.filter((other) => other.id !== tab.id));
          onClose();
        }}
        disabled={!hasOthers}
        className={menuItemClass}
      >
        Close Others
      </button>
      <button
        type="button"
        onClick={() => {
          requestClose(tabs.slice(tabIdx + 1));
          onClose();
        }}
        disabled={!hasRight}
        className={menuItemClass}
      >
        Close to Right
      </button>
      <div className="my-1 border-t border-separator" />
      <button
        type="button"
        onClick={() => {
          navigator.clipboard.writeText(tab.title);
          onClose();
        }}
        className={menuItemClass}
      >
        Copy Title
      </button>
    </div>,
    document.body,
  );
}

function tabIcon(tab: Tab, active: boolean) {
  if (tab.isError && !active) {
    return <AlertCircle size={11} className="shrink-0 text-query-failed" />;
  }
  switch (tab.type) {
    case "table":
      return <Database size={11} className="shrink-0 text-tertiary" />;
    case "query":
      return <Terminal size={11} className="shrink-0 text-tertiary" />;
    case "settings":
      return <Settings size={11} className="shrink-0 text-tertiary" />;
    case "role":
      return <User size={11} className="shrink-0 text-tertiary" />;
    case "schema":
      return <Layers size={11} className="shrink-0 text-tertiary" />;
    default:
      return null;
  }
}

function TabItem({
  tab,
  active,
  requestClose,
  onContextMenu,
}: {
  tab: Tab;
  active: boolean;
  requestClose: CloseRequest;
  onContextMenu: (e: React.MouseEvent) => void;
}) {
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const tabRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (active) tabRef.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [active]);


  return (
    <div
      ref={tabRef}
      role="tab"
      aria-selected={active}
      tabIndex={active ? 0 : -1}
      onClick={() => setActiveTab(tab.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          setActiveTab(tab.id);
        }
      }}
      onContextMenu={onContextMenu}
      className={cn(
        "group flex items-center gap-2 px-3 h-full rounded-t-[var(--radius-control)]",
        "text-xs cursor-default select-none shrink-0",
        "border-b-2",
        active
          ? "bg-content text-label border-b-transparent shadow-[var(--shadow-hairline)]"
          : tab.isError
            ? "text-secondary hover:text-label hover:bg-control transition-colors duration-[var(--motion-fast)] border-b-query-failed"
            : "text-secondary hover:text-label hover:bg-control transition-colors duration-[var(--motion-fast)] border-b-transparent",
      )}
    >
      {tab.isLoading ? (
        <Loader2 size={11} className="shrink-0 animate-spin text-secondary" />
      ) : (
        tabIcon(tab, active)
      )}
      <span className="max-w-[300px] truncate" title={tab.title}>
        {tab.type === "table" ? truncateSmart(tab.title, 48) : tab.title}
      </span>
      {tab.isDirty && !tab.isLoading && (
        <span
          className="w-1.5 h-1.5 rounded-full bg-accent/70 shrink-0"
          aria-label="Unsaved changes"
        />
      )}
      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          requestClose([tab]);
        }}
        className={cn(
          "rounded p-0.5 transition-colors duration-[var(--motion-fast)] shrink-0 ml-0.5",
          "hover:bg-control text-secondary hover:text-label",
          "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100",
          active && "opacity-100",
        )}
        aria-label={`Close ${tab.title}`}
      >
        <X size={11} />
      </button>
    </div>
  );
}

export function TabBar() {
  const { tabs, activeTabId, closeTabs } = useAppStore();
  const confirm = useConfirm();
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const menuTab = tabs.find((tab) => tab.id === contextMenu?.tabId);

  async function requestClose(targets: Tab[]) {
    const dirty = targets.filter((tab) => tab.isDirty);
    if (dirty.length) {
      const confirmed = await confirm({
        title: "Discard unsaved changes?",
        description: dirty.length === 1
          ? `"${dirty[0].title}" has unsaved changes. They will be lost if you close it.`
          : `${dirty.length} tabs have unsaved changes. They will be lost if you close them.`,
        confirmLabel: "Discard",
        cancelLabel: "Cancel",
        destructive: true,
      });
      if (!confirmed) return;
    }
    closeTabs(new Set(targets.map((tab) => tab.id)));
  }

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== "w") return;
      event.preventDefault();
      const active = tabs.find((tab) => tab.id === activeTabId);
      if (active && active.type !== "welcome" && !document.querySelector('[role="dialog"]')) {
        void requestClose([active]);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <>
      <div
        role="tablist"
        data-tauri-drag-region
        className="flex h-9 shrink-0 items-stretch gap-0.5 px-2 pt-1 overflow-x-auto bg-sidebar border-b border-separator"
        style={{ scrollbarWidth: "none" }}
      >
        {tabs.map((tab) => (
          <TabItem
            key={tab.id}
            tab={tab}
            active={tab.id === activeTabId}
            requestClose={requestClose}
            onContextMenu={(e) => {
              e.preventDefault();
              setContextMenu({ tabId: tab.id, x: e.clientX, y: e.clientY });
            }}
          />
        ))}
      </div>
      {contextMenu && menuTab && (
        <TabContextMenu
          menu={contextMenu}
          tab={menuTab}
          requestClose={requestClose}
          tabs={tabs}
          onClose={() => setContextMenu(null)}
        />
      )}
    </>
  );
}
