import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { relaunch } from "@tauri-apps/plugin-process";
import { deferred } from "../../test/deferred";
import { updatesApi } from "./api";
import { UpdateSheet } from "./UpdateSheet";

const subscribe = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: (...args: unknown[]) => subscribe(...args) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
vi.mock("./api", () => ({ updatesApi: { installUpdate: vi.fn() } }));

it("recovers from subscription failure and preserves installation through restart failure", async () => {
  const user = userEvent.setup();
  const close = vi.fn();
  const sheet = (open: boolean) => <UpdateSheet open={open} currentVersion="1" updateVersion="2" notes={null} onClose={close} />;
  const unlisten = vi.fn();
  subscribe.mockRejectedValueOnce(new Error("Cannot listen")).mockResolvedValue(unlisten);
  const install = deferred<void>();
  vi.mocked(updatesApi.installUpdate).mockReturnValue(install.promise);
  const { rerender } = render(sheet(true));
  await user.click(screen.getByText("Download & Install"));
  expect((await screen.findByRole("alert")).textContent).toContain("Cannot listen");
  expect(updatesApi.installUpdate).not.toHaveBeenCalled();
  await user.click(screen.getByText("Download & Install"));
  await user.keyboard("{Escape}");
  expect(close).not.toHaveBeenCalled();
  const progress = subscribe.mock.lastCall![1];
  act(() => {
    progress({ payload: { downloaded: 70, total: 100 } });
    progress({ payload: { downloaded: 20, total: 100 } });
  });
  expect(screen.getByText("70%")).toBeDefined();
  install.resolve();
  await screen.findByText("Restart to Apply");
  expect(unlisten).toHaveBeenCalledOnce();
  rerender(sheet(false));
  rerender(sheet(true));
  const restart = deferred<void>();
  vi.mocked(relaunch).mockReturnValue(restart.promise);
  await user.click(screen.getByText("Restart to Apply"));
  expect(screen.queryByText("Later")).toBeNull();
  restart.reject(new Error("Restart failed"));
  expect((await screen.findByRole("alert")).textContent).toContain("Restart failed");
  expect(screen.getByText("Restart to Apply")).toBeDefined();
  expect(updatesApi.installUpdate).toHaveBeenCalledOnce();
});
