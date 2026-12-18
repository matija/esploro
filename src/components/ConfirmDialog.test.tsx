import { act, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ConfirmProvider, useConfirm } from "./ConfirmDialog";

it("keeps the first prompt and declines overlapping actions", async () => {
  const user = userEvent.setup();
  const { result, unmount } = renderHook(useConfirm, { wrapper: ConfirmProvider });
  let first!: Promise<boolean>;
  let second!: Promise<boolean>;
  act(() => {
    first = result.current({ title: "Discard edits?", description: "Close this tab." });
    second = result.current({ title: "Delete profile?" });
  });
  expect(screen.getByRole("dialog", { name: "Discard edits?" })).toBeDefined();
  await expect(second).resolves.toBe(false);
  await user.click(screen.getByRole("button", { name: "Confirm" }));
  await expect(first).resolves.toBe(true);

  let next!: Promise<boolean>;
  act(() => {
    next = result.current({ title: "Delete profile?", description: "Remove it." });
  });
  expect(screen.getByRole("dialog", { name: "Delete profile?" })).toBeDefined();
  unmount();
  await expect(next).resolves.toBe(false);
});
