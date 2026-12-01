import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DiffView } from "./DiffView";
import { TokenStats } from "./TokenStats";
import { AnalysisPanel } from "./AnalysisPanel";
import { RESULT } from "../test-fixtures";

describe("DiffView", () => {
  it("marks deletions and insertions distinctly", () => {
    render(<DiffView diff={RESULT.diff} />);
    expect(screen.getByTitle("Removed")).toHaveTextContent("Please");
    expect(screen.getByTitle("Added or rewritten")).toHaveTextContent("Strictly");
  });
});

describe("TokenStats", () => {
  it("shows original, optimized, reduction and labels exactness", () => {
    render(<TokenStats report={RESULT.report} />);
    const box = screen.getByTestId("token-stats");
    expect(within(box).getByText("100")).toBeInTheDocument();
    expect(within(box).getByText("40")).toBeInTheDocument();
    expect(within(box).getByText("60")).toBeInTheDocument();
    expect(within(box).getByText("60.0%")).toBeInTheDocument();
    expect(within(box).getByText("exact count")).toBeInTheDocument();
  });

  it("never shows a negative reduction", () => {
    const r = { ...RESULT.report, reduction_tokens: -5, reduction_percent: -5 };
    render(<TokenStats report={r} />);
    expect(screen.queryByText("-5")).not.toBeInTheDocument();
    expect(screen.getByText("0.0%")).toBeInTheDocument();
  });

  it("labels approximate counts as such", () => {
    const o = { ...RESULT.report.original, accuracy: "approximate" as const };
    render(<TokenStats report={{ ...RESULT.report, original: o }} />);
    expect(screen.getByText("approximate")).toBeInTheDocument();
  });
});

describe("AnalysisPanel", () => {
  it("lists warnings by severity and shows heuristic disclaimer for constraints", async () => {
    render(<AnalysisPanel result={RESULT} />);
    const warnings = screen.getByLabelText("Warnings");
    expect(within(warnings).getByText(/Constraint not found/)).toHaveClass("text-danger");
    expect(within(warnings).getByText(/ambiguous/)).toHaveClass("text-warn");
    screen.getByRole("button", { name: /Detected constraints/ }).click();
    expect(await screen.findByText(/Heuristic pattern matching/)).toBeInTheDocument();
    expect(screen.getByText("not found")).toBeInTheDocument();
    expect(screen.getByText("verbatim")).toBeInTheDocument();
  });

  it("reports the change list and shows removed text for inspection", async () => {
    render(<AnalysisPanel result={RESULT} />);
    expect(screen.getByText(/Exact duplicate sentence/)).toBeInTheDocument();
    screen.getByRole("button", { name: /Removed or rewritten/ }).click();
    expect(await screen.findByText(/first copy kept/)).toBeInTheDocument();
  });
});
