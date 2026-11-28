import { type StoreApi } from "zustand/vanilla";
import { useStore } from "zustand";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Radar } from "lucide-react";
import { useModuleFront } from "../../Modulefront";
import { useModuleCommand } from "@/hooks/use-module-command";
import { WorkspaceHeading } from "@/components/WorkspaceHeading";
import { WorkspaceEmptyState } from "@/components/WorkspaceEmptyState";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Field, FieldLabel, FieldDescription } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { PivotSlider } from "@/components/PivotSlider";
import type { ServoModule } from "../servo";
import type { RangefinderModule } from "../rangefinder";
import type { RangePoint, Point, ScanState } from "./schema";
import type { LidarModule } from "./store";
import {
  CellSize,
  MaxAngle,
  GridWidth,
  CanvasSize,
  MaxRange,
  GapBetweenColors,
  RangeBucketCount,
  Clamp,
  pointToIndex,
  AngleToPivot,
  PivotToGrid,
  type Roi,
  normalizeRoi,
  validRoi,
  validScanStep,
  GridCells,
  pointerToGrid,
  GetRangeColor,
  buildRangeLookup,
} from "./geometry";

const scanStateLabels: Record<ScanState, string> = {
  Idol: "Idle",
  Scanning: "Scanning",
  StopScan: "Stopped",
};

type RoiDraft = {
  minX: string;
  minY: string;
  maxX: string;
  maxY: string;
};

function roiToDraft(roi: Roi): RoiDraft {
  return {
    minX: String(roi.min.x),
    minY: String(roi.min.y),
    maxX: String(roi.max.x),
    maxY: String(roi.max.y),
  };
}

function parseIntStrict(raw: string): number {
  const trimmed = raw.trim();
  if (!/^-?\d+$/.test(trimmed)) return Number.NaN;
  return Number(trimmed);
}

function draftToRoi(draft: RoiDraft): Roi {
  return {
    min: { x: parseIntStrict(draft.minX), y: parseIntStrict(draft.minY) },
    max: { x: parseIntStrict(draft.maxX), y: parseIntStrict(draft.maxY) },
  };
}

function PartialLidarNotice({
  lidarId,
  missing,
}: {
  lidarId?: string;
  missing: string[];
}) {
  return (
    <div className="space-y-6">
      <WorkspaceHeading
        eyebrow="Spatial workspace"
        title="LiDAR"
        description="Scan coverage, inspect range samples, and configure the region of interest."
      />
      <Card>
        <CardContent>
          <WorkspaceEmptyState
            icon={Radar}
            title="LiDAR registration incomplete"
            description={
              lidarId
                ? `LiDAR (${lidarId}) is registered, but expected child modules are missing or have unexpected types: ${missing.join(", ")}. Reconnect or trigger rediscovery so all children register.`
                : `Expected LiDAR modules are missing: ${missing.join(", ")}.`
            }
          />
        </CardContent>
      </Card>
    </div>
  );
}

export function LidarView({
  id,
  servoX_id,
  servoY_id,
  range_id,
}: {
  id: string;
  servoX_id: string;
  servoY_id: string;
  range_id: string;
}) {
  const moduleId = useModuleFront((s) => s.LookUpId[id]);
  const servoXId = useModuleFront((s) => s.LookUpId[servoX_id]);
  const servoYId = useModuleFront((s) => s.LookUpId[servoY_id]);
  const rangeId = useModuleFront((s) => s.LookUpId[range_id]);

  const missing: string[] = [];
  if (!moduleId) missing.push(id);
  if (!servoXId) missing.push(servoX_id);
  if (!servoYId) missing.push(servoY_id);
  if (!rangeId) missing.push(range_id);
  if (missing.length > 0 || !moduleId || !servoXId || !servoYId || !rangeId) {
    return <PartialLidarNotice lidarId={moduleId} missing={missing} />;
  }
  return (
    <RegisteredLidarView
      moduleId={moduleId}
      servoX_id={servoXId}
      servoY_id={servoYId}
      range_id={rangeId}
      expectedLabels={{ servoX: servoX_id, servoY: servoY_id, range: range_id }}
    />
  );
}

export function RegisteredLidarView({
  moduleId,
  servoX_id,
  servoY_id,
  range_id,
  expectedLabels,
}: {
  moduleId: string;
  servoX_id: string;
  servoY_id: string;
  range_id: string;
  expectedLabels?: { servoX: string; servoY: string; range: string };
}) {
  const lidar = useModuleFront((s) => s.ModuleRegistry[moduleId]);
  const servoX = useModuleFront((s) => s.ModuleRegistry[servoX_id]);
  const servoY = useModuleFront((s) => s.ModuleRegistry[servoY_id]);
  const range = useModuleFront((s) => s.ModuleRegistry[range_id]);

  const bad: string[] = [];
  if (!lidar || lidar.getState().kind !== "Lidar") bad.push(`lidar (${moduleId})`);
  if (!servoX || servoX.getState().kind !== "Servo")
    bad.push(`${expectedLabels?.servoX ?? servoX_id} (Servo)`);
  if (!servoY || servoY.getState().kind !== "Servo")
    bad.push(`${expectedLabels?.servoY ?? servoY_id} (Servo)`);
  if (!range || range.getState().kind !== "Rangefinder")
    bad.push(`${expectedLabels?.range ?? range_id} (Rangefinder)`);

  if (bad.length > 0 || !lidar || !servoX || !servoY || !range) {
    return <PartialLidarNotice lidarId={moduleId} missing={bad} />;
  }
  return (
    <LidarControls
      key={moduleId}
      lidar={lidar as StoreApi<LidarModule>}
      servoX={servoX as StoreApi<ServoModule>}
      servoY={servoY as StoreApi<ServoModule>}
      range={range as StoreApi<RangefinderModule>}
    />
  );
}

function LidarControls({
  lidar,
  servoX,
  servoY,
  range,
}: {
  lidar: StoreApi<LidarModule>;
  servoX: StoreApi<ServoModule>;
  servoY: StoreApi<ServoModule>;
  range: StoreApi<RangefinderModule>;
}) {
  const moduleId = useStore(lidar, (s) => s.id);
  const lookUpId = useStore(lidar, (s) => s.look_up_id);
  const reportedRoi = useStore(lidar, (s) => s.state.Roi);
  const scanState = useStore(lidar, (s) => s.state.ScanState);
  const points = useStore(lidar, (s) => s.state.PointMap.map);
  const targetPoint = useStore(lidar, (s) => (s.targetReported ? s.state.Target.point : null));
  const setMovePos = useStore(lidar, (s) => s.setMovePos);
  const setRoi = useStore(lidar, (s) => s.setRoi);
  const setStepCmd = useStore(lidar, (s) => s.setStep);
  const startScan = useStore(lidar, (s) => s.startScan);
  const stopScan = useStore(lidar, (s) => s.stopScan);
  const setChangeMotorAngle = useStore(lidar, (s) => s.setChangeMotorAngle);

  const { connected, canWrite, blockedReason, disabled, error, run } = useModuleCommand(false);
  const [roiDraft, setRoiDraft] = useState<RoiDraft>(() =>
    roiToDraft(normalizeRoi(reportedRoi.min, reportedRoi.max)),
  );
  const localRoi = useMemo(() => draftToRoi(roiDraft), [roiDraft]);
  const dirty = useRef(false);
  const [roiMode, setRoiMode] = useState(false);
  const [stepDraft, setStepDraft] = useState("1");
  const step = parseIntStrict(stepDraft);
  const scanning = scanState.state === "Scanning";

  // Coalesce latest motor angle while dragging so the final slider value is never dropped.
  const pendingMotor = useRef<Map<string, number>>(new Map());
  const motorFlushing = useRef(false);
  const queueMotorAngle = useCallback(
    (servoId: string, angle: number) => {
      if (!canWrite) return;
      pendingMotor.current.set(servoId, angle);
      if (motorFlushing.current) return;
      motorFlushing.current = true;
      void (async () => {
        try {
          while (pendingMotor.current.size > 0) {
            const next = pendingMotor.current.entries().next().value as [string, number] | undefined;
            if (!next) break;
            const [targetId, targetAngle] = next;
            pendingMotor.current.delete(targetId);
            await run(() => setChangeMotorAngle(targetId, targetAngle));
          }
        } finally {
          motorFlushing.current = false;
        }
      })();
    },
    [canWrite, run, setChangeMotorAngle],
  );

  // Reports refresh the draft until a local edit; an explicit reset resumes synchronization.
  useEffect(() => {
    if (!dirty.current) {
      setRoiDraft(roiToDraft(normalizeRoi(reportedRoi.min, reportedRoi.max)));
    }
  }, [reportedRoi]);

  const updateRoiFromCanvas = useCallback((roi: Roi) => {
    dirty.current = true;
    setRoiDraft(roiToDraft(roi));
  }, []);

  const updateRoiDraft = useCallback((next: RoiDraft) => {
    dirty.current = true;
    setRoiDraft(next);
  }, []);

  const markDirty = useCallback(() => {
    dirty.current = true;
  }, []);

  const validLocalRoi = validRoi(localRoi);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <WorkspaceHeading
          eyebrow="Spatial workspace"
          title="LiDAR"
          description="Scan coverage, inspect range samples, and configure the region of interest."
        />
        <Badge variant="outline">
          {connected ? "Connected" : "Disconnected"} · {lookUpId || moduleId}
        </Badge>
      </div>
      <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1.4fr)_minmax(20rem,1fr)]">
        <PlayGround
          points={points}
          roi={validLocalRoi ? localRoi : null}
          roiMode={roiMode}
          onSelectionStart={markDirty}
          onRoiChange={updateRoiFromCanvas}
          target={targetPoint}
          disabled={disabled || scanning}
          onMove={(p) => void run(() => setMovePos(p))}
        />
        <div className="grid gap-4">
          <RoiConfig
            id={moduleId}
            draft={roiDraft}
            roi={localRoi}
            valid={validLocalRoi}
            onChange={updateRoiDraft}
          />
          <Card>
            <CardHeader className="border-b">
              <CardTitle>Scan controls</CardTitle>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="flex items-center justify-between gap-3">
                <Badge variant="secondary">{scanStateLabels[scanState.state]}</Badge>
                <span className="text-xs text-muted-foreground">
                  {scanState.scan_time.toFixed(1)} s · {points.length.toLocaleString()} samples
                </span>
              </div>
              <Field>
                <div className="flex items-center justify-between gap-3">
                  <FieldLabel htmlFor={`${moduleId}-roi-mode`}>ROI selection</FieldLabel>
                  <Switch
                    id={`${moduleId}-roi-mode`}
                    checked={roiMode}
                    onCheckedChange={setRoiMode}
                  />
                </div>
                <FieldDescription>
                  {roiMode
                    ? "Select two corners, then send the ROI."
                    : "Click the canvas to move to that pivot position."}
                </FieldDescription>
              </Field>
              <div className="flex flex-wrap gap-2">
                <Button
                  disabled={disabled || scanning || !validLocalRoi}
                  onClick={() => void run(() => setRoi(localRoi.min, localRoi.max))}
                >
                  Send ROI
                </Button>
                <Button
                  variant="outline"
                  onClick={() => {
                    dirty.current = false;
                    setRoiDraft(roiToDraft(normalizeRoi(reportedRoi.min, reportedRoi.max)));
                  }}
                >
                  Use reported ROI
                </Button>
              </div>
              <Field>
                <FieldLabel htmlFor={`${moduleId}-step`}>Scan step · degrees</FieldLabel>
                <Input
                  id={`${moduleId}-step`}
                  type="number"
                  min={1}
                  max={MaxAngle}
                  step={1}
                  value={stepDraft}
                  onChange={(e) => setStepDraft(e.target.value)}
                />
                <FieldDescription>
                  Use a whole step that divides both ROI spans. Start sends this ROI and step before
                  scanning.
                </FieldDescription>
              </Field>
              <div className="flex flex-wrap gap-2">
                <Button
                  disabled={disabled || scanning || !validScanStep(step, localRoi)}
                  onClick={() =>
                    void run(async () => {
                      await setRoi(localRoi.min, localRoi.max);
                      await setStepCmd(step);
                      await startScan();
                    })
                  }
                >
                  Start scan
                </Button>
                <Button
                  variant="outline"
                  disabled={disabled}
                  onClick={() => void run(stopScan)}
                >
                  Stop scan
                </Button>
              </div>
              <RangeTelemetry store={range} />
              {blockedReason && (
                <p role="status" className="text-xs text-muted-foreground">
                  {blockedReason}
                </p>
              )}
              {error && (
                <p role="alert" className="text-sm text-destructive">
                  {error}
                </p>
              )}
              {!connected && (
                <p className="text-xs text-muted-foreground">
                  Disconnected · Last reported readings
                </p>
              )}
            </CardContent>
          </Card>
        </div>
      </div>
      <Card>
        <CardHeader className="border-b">
          <CardTitle>Motor angles</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-6 sm:grid-cols-2">
          <MotorAngleConfig
            store={servoX}
            label="X pivot"
            disabled={!canWrite || scanning}
            onChange={(angle) => queueMotorAngle(servoX.getState().id, angle)}
          />

          <MotorAngleConfig
            store={servoY}
            label="Y pivot"
            disabled={!canWrite || scanning}
            onChange={(angle) => queueMotorAngle(servoY.getState().id, angle)}
          />
        </CardContent>
      </Card>
    </div>
  );
}

function MotorAngleConfig({
  store,
  label,
  disabled,
  onChange,
}: {
  store: StoreApi<ServoModule>;
  label: string;
  disabled: boolean;
  onChange: (angle: number) => void;
}) {
  const angle = useStore(store, (s) => s.state.Angle);
  return (
    <PivotSlider
      value={angle ?? 0}
      label={label}
      min={-90}
      max={90}
      step={1}
      disabled={disabled}
      onValueChange={onChange}
      showValue
      formatValue={(v) => `${v}°`}
    />
  );
}

function RangeTelemetry({ store }: { store: StoreApi<RangefinderModule> }) {
  const state = useStore(store, (s) => s.state);
  return (
    <p className="text-xs text-muted-foreground">
      Sensor:{" "}
      {state.RangingState
        ? state.RangingState.is_ranging
          ? "Ranging"
          : "Stopped"
        : "Not reported"}{" "}
      · Last separate reading: {state.Range ? `${state.Range.millimeters} mm` : "Not reported"}
    </p>
  );
}

function RoiConfig({
  id,
  draft,
  valid,
  onChange,
}: {
  id: string;
  draft: RoiDraft;
  roi: Roi;
  valid: boolean;
  onChange: (draft: RoiDraft) => void;
}) {
  const fields: { key: keyof RoiDraft; label: string; htmlId: string }[] = [
    { key: "minX", label: "Minimum X", htmlId: `${id}-min-x` },
    { key: "minY", label: "Minimum Y", htmlId: `${id}-min-y` },
    { key: "maxX", label: "Maximum X", htmlId: `${id}-max-x` },
    { key: "maxY", label: "Maximum Y", htmlId: `${id}-max-y` },
  ];
  return (
    <Card>
      <CardHeader className="border-b">
        <CardTitle>ROI · pivot degrees</CardTitle>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid grid-cols-2 gap-3">
          {fields.map(({ key, label, htmlId }) => (
            <Field key={key}>
              <FieldLabel htmlFor={htmlId}>{label}</FieldLabel>
              <Input
                id={htmlId}
                type="text"
                inputMode="numeric"
                value={draft[key]}
                onChange={(e) => onChange({ ...draft, [key]: e.target.value })}
              />
            </Field>
          ))}
        </div>
        <p className="text-xs text-muted-foreground">
          −90° to +90° on both axes. Canvas selection and these fields share one draft.
        </p>
        {!valid && (
          <p role="status" className="text-xs text-muted-foreground">
            Enter whole pivot angles with minimum ≤ maximum on each axis.
          </p>
        )}
      </CardContent>
    </Card>
  );
}

function PlayGround({
  points,
  roi,
  roiMode,
  onSelectionStart,
  onRoiChange,
  target,
  disabled,
  onMove,
}: {
  points: RangePoint[];
  roi: Roi | null;
  roiMode: boolean;
  onSelectionStart: () => void;
  onRoiChange: (roi: Roi) => void;
  target: Point | null;
  disabled: boolean;
  onMove: (point: Point) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const baseCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const [hovered, setHovered] = useState<number | null>(null);
  const [anchor, setAnchor] = useState<Point | null>(null);
  const [keyboardPoint, setKeyboardPoint] = useState<Point>({ x: 90, y: 90 });
  const [themeRevision, setThemeRevision] = useState(0);
  const ranges = useMemo(() => buildRangeLookup(points), [points]);
  const hoveredCell = hovered === null ? null : GridCells[hovered];

  // Clear unfinished two-corner selection only when exiting ROI mode.
  useEffect(() => {
    if (!roiMode) setAnchor(null);
  }, [roiMode]);

  // Separate DOM theme observer so pointer movement never tears down MutationObserver.
  useEffect(() => {
    const observer = new MutationObserver(() => setThemeRevision((v) => v + 1));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class", "style"],
    });
    return () => observer.disconnect();
  }, []);

  // Render static grid + measured range heatmap once per `ranges` / theme change onto an offscreen canvas.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let offscreen = baseCanvasRef.current;
    if (!offscreen) {
      offscreen = document.createElement("canvas");
      offscreen.width = CanvasSize;
      offscreen.height = CanvasSize;
      baseCanvasRef.current = offscreen;
    }
    const ctx = offscreen.getContext("2d");
    if (!ctx) return;

    const style = getComputedStyle(canvas);
    const token = (name: string) => style.getPropertyValue(`--${name}`).trim();
    const normalColor = token("muted");
    ctx.fillStyle = token("border");
    ctx.fillRect(0, 0, CanvasSize, CanvasSize);

    // Fill background grid cells in one color, then paint only cells that have range data.
    ctx.fillStyle = normalColor;
    for (const cell of GridCells) {
      ctx.fillRect(
        cell.gridPoint.x * CellSize,
        cell.gridPoint.y * CellSize,
        CellSize - 0.5,
        CellSize - 0.5,
      );
    }
    for (const cell of GridCells) {
      const distance = ranges[cell.index];
      if (distance === undefined) continue;
      ctx.fillStyle = GetRangeColor(distance, normalColor);
      ctx.fillRect(
        cell.gridPoint.x * CellSize,
        cell.gridPoint.y * CellSize,
        CellSize - 0.5,
        CellSize - 0.5,
      );
    }
  }, [ranges, themeRevision]);

  // Fast O(1) composite pass on hover, ROI, or target updates.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let frame = 0;
    const draw = () => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const style = getComputedStyle(canvas);
      const token = (name: string) => style.getPropertyValue(`--${name}`).trim();

      if (baseCanvasRef.current) {
        ctx.drawImage(baseCanvasRef.current, 0, 0);
      } else {
        ctx.fillStyle = token("muted");
        ctx.fillRect(0, 0, CanvasSize, CanvasSize);
      }

      const previewRoi =
        roiMode && anchor
          ? normalizeRoi(anchor, hoveredCell?.pivotPoint ?? anchor)
          : roi;

      // Precedence: hover > ROI > measured range > empty cell.
      if (previewRoi) {
        const g1 = PivotToGrid(previewRoi.max);
        const g2 = PivotToGrid(previewRoi.min);
        const minGX = Math.min(g1.x, g2.x);
        const maxGX = Math.max(g1.x, g2.x);
        const minGY = Math.min(g1.y, g2.y);
        const maxGY = Math.max(g1.y, g2.y);
        ctx.fillStyle = token("primary");
        for (let gy = minGY; gy <= maxGY; gy += 1) {
          for (let gx = minGX; gx <= maxGX; gx += 1) {
            ctx.fillRect(gx * CellSize, gy * CellSize, CellSize - 0.5, CellSize - 0.5);
          }
        }
      }

      if (hoveredCell) {
        ctx.fillStyle = token("foreground");
        ctx.fillRect(
          hoveredCell.gridPoint.x * CellSize,
          hoveredCell.gridPoint.y * CellSize,
          CellSize - 0.5,
          CellSize - 0.5,
        );
      }

      if (
        target &&
        [target.x, target.y].every((v) => Number.isInteger(v) && v >= -90 && v <= 90)
      ) {
        const targetGrid = PivotToGrid(target);
        ctx.strokeStyle = token("foreground");
        ctx.lineWidth = 1.5;
        ctx.strokeRect(
          targetGrid.x * CellSize - 2,
          targetGrid.y * CellSize - 2,
          CellSize + 4,
          CellSize + 4,
        );
      }
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [ranges, themeRevision, roi, hoveredCell, anchor, roiMode, target]);

  // Pointer and keyboard selection share grid-to-pivot conversion and ROI commit logic.
  const select = (grid: Point) => {
    const pivot = AngleToPivot(grid);
    setKeyboardPoint(grid);
    if (roiMode) {
      if (anchor) {
        onRoiChange(normalizeRoi(anchor, pivot));
        setAnchor(null);
      } else {
        onSelectionStart();
        setAnchor(pivot);
      }
    } else if (!disabled) {
      onMove(pivot);
    }
  };
  return (
    <Card>
      <CardHeader className="border-b">
        <CardTitle>Scan map</CardTitle>
        <p className="text-xs text-muted-foreground">
          {roiMode
            ? anchor
              ? "Select the second corner · Escape cancels"
              : "Select the first ROI corner"
            : disabled
              ? "Hover to inspect · Movement unavailable"
              : "Click to move · Arrow keys navigate, Enter selects"}
        </p>
      </CardHeader>
      <CardContent className="space-y-3">
        <div className="mx-auto w-full" style={{ maxWidth: CanvasSize }}>
          <canvas
            ref={canvasRef}
            width={CanvasSize}
            height={CanvasSize}
            tabIndex={0}
            role="img"
            aria-label="LiDAR angular grid. Arrow keys navigate cells; Enter selects a corner in ROI mode or moves the LiDAR. Escape cancels selection."
            className="block aspect-square h-auto w-full rounded-xl border border-border bg-muted outline-none focus-visible:ring-2 focus-visible:ring-ring"
            onPointerMove={(event) => {
              const pointerGrid = pointerToGrid(
                event.clientX,
                event.clientY,
                event.currentTarget.getBoundingClientRect(),
              );
              setHovered(pointToIndex(pointerGrid));
            }}
            onPointerLeave={() => setHovered(null)}
            onBlur={() => setHovered(null)}
            onClick={(event) =>
              select(
                pointerToGrid(
                  event.clientX,
                  event.clientY,
                  event.currentTarget.getBoundingClientRect(),
                ),
              )
            }
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setAnchor(null);
                return;
              }
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                select(keyboardPoint);
                return;
              }
              const delta: Record<string, Point> = {
                ArrowLeft: { x: -1, y: 0 },
                ArrowRight: { x: 1, y: 0 },
                ArrowUp: { x: 0, y: -1 },
                ArrowDown: { x: 0, y: 1 },
              };
              const d = delta[event.key];
              if (!d) return;
              event.preventDefault();
              const p = {
                x: Clamp(keyboardPoint.x + d.x, 0, GridWidth - 1),
                y: Clamp(keyboardPoint.y + d.y, 0, GridWidth - 1),
              };
              setKeyboardPoint(p);
              setHovered(pointToIndex(p));
            }}
          >
            Your browser needs Canvas support to show the angular map.
          </canvas>
        </div>
        <div
          className="min-h-8 rounded-md bg-muted/40 px-3 py-2 font-mono text-xs text-muted-foreground"
          aria-live="off"
        >
          {hoveredCell ? (
            <>
              Grid / canvas angle ({hoveredCell.gridPoint.x}°, {hoveredCell.gridPoint.y}°) · Pivot (
              {hoveredCell.pivotPoint.x}°, {hoveredCell.pivotPoint.y}°) · Range{" "}
              {ranges[hoveredCell.index] === undefined ? "No data" : `${ranges[hoveredCell.index]} mm`}
            </>
          ) : (
            "Hover a cell to inspect its coordinates and range."
          )}
        </div>
        <div className="flex h-2 overflow-hidden rounded-full" aria-hidden="true">
          {Array.from({ length: RangeBucketCount }, (_, bucket) => (
            <span
              key={bucket}
              className="flex-1"
              style={{
                backgroundColor: GetRangeColor(bucket * GapBetweenColors),
              }}
            />
          ))}
        </div>
        <div className="flex justify-between text-xs text-muted-foreground">
          <span>Near · 0 mm</span>
          <span>{GapBetweenColors} mm bands · ROI overrides range</span>
          <span>Far · {MaxRange} mm</span>
        </div>
      </CardContent>
    </Card>
  );
}
