import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { GridCopyActions } from "./GridCopyActions";

it("copies the selected cell, its column name, and the row in both formats", async () => {
  const user = userEvent.setup();
  const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  const onClose = vi.fn();
  render(
    <GridCopyActions
      rowData={[{ t: "null" }, { t: "text", v: 'a,"b"\nc' }]}
      columns={[{ name: "id" }, { name: "name" }]}
      cellValue={null}
      colName="id"
      onClose={onClose}
    />,
  );

  await user.click(screen.getByRole("button", { name: /^Copy Column Name/ }));
  await user.click(screen.getByRole("button", { name: /^Copy Value/ }));
  await user.click(screen.getByRole("button", { name: "Copy Row as JSON" }));
  await user.click(screen.getByRole("button", { name: "Copy Row as CSV" }));

  expect(writeText.mock.calls).toEqual([
    ["id"],
    [""],
    ['{"id":null,"name":"a,\\"b\\"\\nc"}'],
    [',"a,""b""\nc"'],
  ]);
  expect(onClose).toHaveBeenCalledTimes(4);
  writeText.mockRestore();
});
