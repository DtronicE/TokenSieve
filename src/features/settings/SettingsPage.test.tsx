import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

vi.mock("../../lib/api", async () => {
  const actual = await vi.importActual<typeof import("../../lib/api")>("../../lib/api");
  return { ...actual, inTauri: () => false };
});

import { SettingsPage } from "./SettingsPage";
import { SettingsProvider } from "../../hooks/useSettings";

describe("SettingsPage", () => {
  const setup = () => render(<SettingsProvider><SettingsPage /></SettingsProvider>);

  it("defaults favour privacy: content history is off", () => {
    setup();
    expect(screen.getByRole("switch", { name: /Also store the text/ })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: /Copy optimized text to the clipboard automatically/ })).not.toBeChecked();
  });

  it("changes the theme on the document element", async () => {
    setup();
    await userEvent.selectOptions(screen.getByLabelText("Theme"), "light");
    expect(document.documentElement.dataset.theme).toBe("light");
    await userEvent.selectOptions(screen.getByLabelText("Theme"), "dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("opens the licenses modal and closes it with Escape", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Open source licenses" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
