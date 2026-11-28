// Regression tests for LiDAR geometry & canvas cell color precedence (MERIDIAN 3, ISS-0020).
import { describe, expect, test } from "bun:test";
import {
  GridCells,
  GridWidth,
  buildRangeLookup,
  pointToIndex,
  resolveCellColor,
  validRoi,
  validScanStep,
} from "../src/lib/Modules/lidar/geometry";

const colors = {
  normal: "#111111",
  roi: "#222222",
  hover: "#333333",
};

describe("resolveCellColor", () => {
  const centerCell = GridCells[pointToIndex({ x: 90, y: 90 })]; // pivot (0, 0)
  const roiCoveringCenter = { min: { x: -10, y: -10 }, max: { x: 10, y: 10 } };

  test("highlights hovered cell even when roi is null", () => {
    expect(resolveCellColor(centerCell, 500, null, centerCell.index, colors)).toBe(colors.hover);
  });

  test("hover takes precedence over ROI and measured range", () => {
    expect(resolveCellColor(centerCell, 500, roiCoveringCenter, centerCell.index, colors)).toBe(colors.hover);
  });

  test("ROI takes precedence over measured range", () => {
    expect(resolveCellColor(centerCell, 500, roiCoveringCenter, null, colors)).toBe(colors.roi);
  });

  test("0 mm is rendered as a measured range color rather than empty cell", () => {
    const color = resolveCellColor(centerCell, 0, null, null, colors);
    expect(color).not.toBe(colors.normal);
    expect(color.startsWith("hsl(")).toBe(true);
  });

  test("undefined distance falls back to normal color", () => {
    expect(resolveCellColor(centerCell, undefined, null, null, colors)).toBe(colors.normal);
  });
});

describe("buildRangeLookup and validation", () => {
  test("ignores out-of-grid points and preserves valid 0 mm measurements", () => {
    const lookup = buildRangeLookup([
      { x: 0, y: 0, distant: 0 },
      { x: 120, y: 0, distant: 500 },
      { x: -10, y: 10, distant: 1200 },
    ]);
    expect(lookup).toHaveLength(GridWidth * GridWidth);
    expect(lookup[pointToIndex({ x: 90, y: 90 })]).toBe(0);
    expect(lookup[pointToIndex({ x: 100, y: 80 })]).toBe(1200);
  });

  test("validRoi and validScanStep enforce integer bounds and divisibility", () => {
    expect(validRoi({ min: { x: -90, y: -90 }, max: { x: 90, y: 90 } })).toBe(true);
    expect(validRoi({ min: { x: -91, y: 0 }, max: { x: 0, y: 0 } })).toBe(false);
    expect(validRoi({ min: { x: 10, y: 0 }, max: { x: 0, y: 0 } })).toBe(false);
    expect(validScanStep(10, { min: { x: -20, y: -10 }, max: { x: 20, y: 10 } })).toBe(true);
    expect(validScanStep(7, { min: { x: -20, y: -10 }, max: { x: 20, y: 10 } })).toBe(false);
  });
});
