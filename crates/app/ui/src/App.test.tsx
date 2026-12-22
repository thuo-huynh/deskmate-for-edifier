import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { fireEvent } from "@testing-library/react";
import { App } from "./App";
import { combination } from "./components/Settings";
import { fakeBackend, linkedView } from "./fake-backend";

async function open(patch = {}) {
  const backend = fakeBackend({ ...linkedView(), shown_language: "en", ...patch });
  render(<App backend={backend} />);
  await screen.findByRole("button", { name: "Settings" });
  return backend;
}

test("moving a Band asks for that Band only", async () => {
  const backend = await open();
  fireEvent.change(screen.getByRole("slider", { name: "1000 Hz" }), { target: { value: "2" } });
  expect(backend.sent).toEqual([{ type: "set_band_gain", index: 2, gain_db: 2 }]);
  expect(screen.getByRole("slider", { name: "1000 Hz" })).toHaveAttribute("aria-valuetext", "+2.0 dB");
});

test("a Saved Curve is applied, then renamed", async () => {
  const backend = await open();
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Night" }));
  await user.click(screen.getByRole("button", { name: "Rename" }));
  const name = screen.getByRole("textbox", { name: "Name this curve" });
  await user.clear(name);
  await user.type(name, "Late{Enter}");
  expect(backend.sent).toEqual([
    { type: "apply_curve", name: "Night" },
    { type: "rename_curve", name: "Night", new_name: "Late" },
  ]);
});

test("an Unknown Speaker shows its report and no controls", async () => {
  await open({
    speaker: { model: null, name: "EDIFIER X", firmware: "1.0.3", verified: false },
    report: "Unknown Speaker\nName: EDIFIER X\n",
  });
  expect(screen.getByText(/Name: EDIFIER X/)).toBeInTheDocument();
  expect(screen.queryByRole("slider")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Copy report" })).toBeInTheDocument();
});

test("a released Speaker offers to take it back", async () => {
  const backend = await open({ link: "released" });
  await userEvent.click(screen.getByRole("button", { name: "Take back" }));
  expect(backend.sent).toEqual([{ type: "take_back" }]);
});

test("the language can be changed", async () => {
  await open();
  await userEvent.click(screen.getByRole("button", { name: "Settings" }));
  await userEvent.click(screen.getByRole("button", { name: "Tiếng Việt" }));
  expect(screen.getByRole("button", { name: "Quay lại" })).toBeInTheDocument();
});

test("a Hotkey needs Ctrl, Alt or the system key", () => {
  const press = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, code: "KeyK" };
  expect(combination({ ...press, shiftKey: true })).toBeNull();
  expect(combination({ ...press, ctrlKey: true, shiftKey: true })).toBe("Ctrl+Shift+K");
  expect(combination({ ...press, ctrlKey: true, code: "ControlLeft" })).toBeNull();
});
