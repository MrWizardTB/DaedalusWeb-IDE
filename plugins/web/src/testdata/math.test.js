import { describe, it, expect } from "vitest";

describe("math", () => {
  describe("adding", () => {
    it("adds two numbers", () => {
      expect(1 + 2).toBe(3);
    });
    it("fails on purpose", () => {
      expect(1 + 1).toBe(3);
    });
  });
  it.skip("is skipped", () => {});
  it.each([1, 2])("doubles %i", (n) => {
    expect(n * 2).toBe(n + n);
  });
  it("has 'quotes' \"too\" (and $money)", () => {
    expect(true).toBe(true);
  });
});
