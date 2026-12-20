import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { RolePicker } from "./RolePicker";

const roles = Array.from({ length: 2000 }, (_, i) => ({ name: `role_${i}` }));

afterEach(() => vi.restoreAllMocks());

function renderPicker() {
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
    return this.tagName === "LI" ? 26 : 144;
  });
  const onSelect = vi.fn();
  const props = {
    label: "Search roles",
    roles,
    excluded: new Set(["role_0"]),
    onSelect,
    className: "mb-2",
  };
  const { rerender } = render(<RolePicker {...props} open />);
  return {
    onSelect,
    setOpen: (open: boolean) => rerender(<RolePicker {...props} open={open} />),
  };
}

it("windows a large list and lets a search reach roles outside the viewport", async () => {
  const user = userEvent.setup();
  const { onSelect } = renderPicker();
  const input = screen.getByRole("textbox");
  expect(document.activeElement).toBe(input);
  expect(screen.getAllByRole("button").length).toBeLessThan(20);
  expect(screen.getAllByRole("listitem")[0].getAttribute("aria-setsize")).toBe("1999");
  expect(screen.queryByText("role_1999")).toBeNull();

  const viewport = screen.getByRole("list").parentElement!;
  viewport.scrollTop = 1999 * 26 - 144;
  fireEvent.scroll(viewport);
  expect(screen.getByText("role_1999")).toBeDefined();
  expect(screen.queryByText("role_1")).toBeNull();

  await user.type(input, "ROLE_0");
  expect(viewport.scrollTop).toBe(0);
  expect(screen.getByText("No roles available")).toBeDefined();
  await user.clear(input);
  await user.type(input, "LE_1999");
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "role_1999" }));
  await user.keyboard("{Enter}");
  expect(onSelect).toHaveBeenCalledWith("role_1999");
});

it("retains a search on toggle and clears it after selection", async () => {
  const user = userEvent.setup();
  const { setOpen } = renderPicker();
  await user.type(screen.getByRole("textbox"), "1234");
  setOpen(false);
  expect(screen.queryByRole("textbox")).toBeNull();
  setOpen(true);
  expect(screen.getByDisplayValue("1234")).toBeDefined();
  await user.click(screen.getByRole("button", { name: "role_1234" }));
  setOpen(false);
  setOpen(true);
  expect(screen.getByDisplayValue("")).toBeDefined();
  expect(screen.getByText("role_1")).toBeDefined();
});
