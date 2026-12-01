import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { RESULT } from "../../test-fixtures";

vi.mock("../../lib/api", async () => {
  const actual = await vi.importActual<typeof import("../../lib/api")>("../../lib/api");
  return {
    ...actual,
    inTauri: () => false,
    api: {
      optimize: vi.fn(),
      count: vi.fn().mockResolvedValue({ model_id: "openai-o200k", model_name: "x", tokens: 12, chars: 50, words: 9, accuracy: "exact", method: "m" }),
      historyAdd: vi.fn().mockResolvedValue(null),
      readTextFile: vi.fn(),
      writeTextFile: vi.fn(),
    },
  };
});

import { api } from "../../lib/api";
import { OptimizerPage } from "./OptimizerPage";
import { SettingsProvider } from "../../hooks/useSettings";

const setup = () => render(<SettingsProvider><OptimizerPage incoming={null} onRoute={() => undefined} /></SettingsProvider>);

describe("OptimizerPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    (api.optimize as ReturnType<typeof vi.fn>).mockResolvedValue(RESULT);
    (api.count as ReturnType<typeof vi.fn>).mockResolvedValue({ model_id: "openai-o200k", model_name: "x", tokens: 12, chars: 50, words: 9, accuracy: "exact", method: "m" });
  });

  it("shows an empty state and refuses to optimize empty input with a real message", async () => {
    setup();
    expect(screen.getByText("Nothing optimized yet")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /^Optimize$/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Paste some text");
    expect(api.optimize).not.toHaveBeenCalled();
  });

  it("sends text, strategy and model to the engine and renders the report", async () => {
    setup();
    await userEvent.type(screen.getByLabelText("Input text"), "hello there");
    await userEvent.selectOptions(screen.getByLabelText("Compression strategy"), "aggressive");
    await userEvent.click(screen.getByRole("button", { name: /^Optimize$/ }));
    await waitFor(() => expect(api.optimize).toHaveBeenCalledTimes(1));
    expect(api.optimize).toHaveBeenCalledWith(expect.objectContaining({ text: "hello there", mode: "aggressive", model_id: "openai-o200k" }));
    expect(await screen.findByTestId("token-stats")).toBeInTheDocument();
    expect(screen.getByLabelText("Optimized text")).toHaveTextContent("Write a Rust program. Do not use unsafe.");
    expect(screen.getByRole("button", { name: /Copy optimized/ })).toBeEnabled();
  });

  it("shows the engine's error message when optimization fails", async () => {
    (api.optimize as ReturnType<typeof vi.fn>).mockRejectedValue(new Error("the input is 99 bytes, which exceeds the configured limit"));
    setup();
    await userEvent.type(screen.getByLabelText("Input text"), "x y z");
    await userEvent.click(screen.getByRole("button", { name: /^Optimize$/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("exceeds the configured limit");
    expect(screen.queryByTestId("token-stats")).not.toBeInTheDocument();
  });

  it("copies the optimized text to the clipboard", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText, readText: vi.fn() }, configurable: true });
    setup();
    fireEvent.change(screen.getByLabelText("Input text"), { target: { value: "abc def" } });
    await userEvent.click(screen.getByRole("button", { name: /^Optimize$/ }));
    await screen.findByTestId("token-stats");
    await userEvent.click(screen.getByRole("button", { name: /Copy optimized/ }));
    expect(writeText).toHaveBeenCalledWith(RESULT.optimized);
    expect(await screen.findByRole("status")).toHaveTextContent("Copied");
  });

  it("Ctrl+Enter optimizes and Ctrl+Shift+C copies", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText, readText: vi.fn() }, configurable: true });
    setup();
    fireEvent.change(screen.getByLabelText("Input text"), { target: { value: "abc def" } });
    fireEvent.keyDown(window, { key: "Enter", ctrlKey: true });
    await screen.findByTestId("token-stats");
    fireEvent.keyDown(window, { key: "C", ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(RESULT.optimized));
  });

  it("Clear then Undo restores the previous input", async () => {
    setup();
    await userEvent.type(screen.getByLabelText("Input text"), "keep me");
    await userEvent.click(screen.getByRole("button", { name: /Clear/ }));
    expect(screen.getByLabelText("Input text")).toHaveValue("");
    await userEvent.click(screen.getByRole("button", { name: /Undo last input change/ }));
    expect(screen.getByLabelText("Input text")).toHaveValue("keep me");
  });

  it("switches between optimized, side-by-side and diff views", async () => {
    setup();
    fireEvent.change(screen.getByLabelText("Input text"), { target: { value: "abc def" } });
    await userEvent.click(screen.getByRole("button", { name: /^Optimize$/ }));
    await screen.findByTestId("token-stats");
    await userEvent.click(screen.getByRole("tab", { name: "Diff" }));
    expect(screen.getByTestId("diff-view")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("tab", { name: "Side by side" }));
    // "Original" appears as a stat label and as the compare column heading
    expect(screen.getAllByText("Original").length).toBeGreaterThanOrEqual(2);
  });

  it("explains that desktop-only actions need the app when the bridge is missing", async () => {
    const { api: real } = await vi.importActual<typeof import("../../lib/api")>("../../lib/api");
    await expect(real.models()).rejects.toThrow(/desktop app/);
  });
});
