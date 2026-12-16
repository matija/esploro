import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useAppStore, type RecentObject } from "../../store";
import { RecentObjectsSection } from "./RecentObjectsSection";

const table: RecentObject = {
  type: "table",
  title: "public.users",
  database: "app",
  schema: "public",
  table: "users",
  connectionId: "prod",
  sessionId: "old-session",
  timestamp: Date.now(),
};

beforeEach(() => {
  useAppStore.setState({
    activeSessions: {},
    recentObjects: [table],
    tabs: [],
    activeTabId: null,
  });
});

it("keeps a recent table disabled until its own connection is active", async () => {
  const user = userEvent.setup();
  const { connectSession, disconnectSession } = useAppStore.getState();
  render(<RecentObjectsSection />);
  const row = screen.getByRole<HTMLButtonElement>("button");

  expect(row.disabled).toBe(true);
  await user.click(row);
  act(() => connectSession("staging", "other-session"));
  expect(row.disabled).toBe(true);
  await user.click(row);
  expect(useAppStore.getState().tabs).toHaveLength(0);

  act(() => connectSession("prod", "new-session"));
  await user.click(row);
  expect(useAppStore.getState().tabs).toMatchObject([
    { type: "table", sessionId: "new-session", tableContext: { connectionId: "prod" } },
  ]);

  act(() => disconnectSession("prod"));
  expect(row.disabled).toBe(true);
});

it("keeps views offline while saved queries can still open for editing", async () => {
  const user = userEvent.setup();
  useAppStore.setState({
    recentObjects: [
      { ...table, type: "view" },
      { type: "query", title: "Report", sql: "select 1", timestamp: Date.now() },
    ],
  });
  render(<RecentObjectsSection />);

  await user.click(screen.getByRole("button", { name: /public.users/ }));
  await user.click(screen.getByRole("button", { name: /Report/ }));
  expect(useAppStore.getState().tabs).toMatchObject([
    { type: "query", queryContext: { sql: "select 1" } },
  ]);
});
