import { describe, expect, it } from "vitest";
import { formatPageRanges, parsePageRanges } from "./pages";

describe("parsePageRanges", () => {
  it("parses ranges and singles", () => expect(parsePageRanges("1-3, 5, 7–8", 10)).toEqual([1, 2, 3, 5, 7, 8]));
  it("dedups and sorts", () => expect(parsePageRanges("5,1-2,2", 10)).toEqual([1, 2, 5]));
  it("rejects out of range, reversed and garbage", () => {
    expect(parsePageRanges("0-2", 10)).toBeNull();
    expect(parsePageRanges("3-1", 10)).toBeNull();
    expect(parsePageRanges("1-11", 10)).toBeNull();
    expect(parsePageRanges("a,b", 10)).toBeNull();
    expect(parsePageRanges("", 10)).toBeNull();
  });
});

describe("formatPageRanges", () => {
  it("collapses runs", () => expect(formatPageRanges([1, 2, 3, 5, 7, 8])).toBe("1–3, 5, 7–8"));
  it("handles empty", () => expect(formatPageRanges([])).toBe(""));
});
