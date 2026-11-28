import { z } from "zod";

const u16 = z.number().int().min(0).max(65_535);
const i32 = z.number().int().min(-2_147_483_648).max(2_147_483_647);

export const RangePointSchema = z.strictObject({
  x: i32,
  y: i32,
  distant: u16,
});

export type RangePoint = z.infer<typeof RangePointSchema>;

/** Wire Point for incoming telemetry (unbounded i32 in Rust protocol). */
export const WirePointSchema = z.strictObject({
  x: i32,
  y: i32,
});

/** Bounded pivot Point for outgoing LiDAR commands (-90..=90 degrees). */
export const PointSchema = z.strictObject({
  x: z.number().int().min(-90).max(90),
  y: z.number().int().min(-90).max(90),
});

export type Point = z.infer<typeof WirePointSchema>;

export const ScanStateSchema = z.enum(["Idol", "Scanning", "StopScan"]);

export type ScanState = z.infer<typeof ScanStateSchema>;

export const LidarEventSchema = z.union([
  z.strictObject({
    Roi: z.strictObject({
      min: WirePointSchema,
      max: WirePointSchema,
    }),
  }),

  z.strictObject({
    PointMap: z.strictObject({
      max_chunk: i32,
      curr_chunk: i32,
      map: z.array(RangePointSchema),
    }),
  }),

  z.strictObject({
    Target: z.strictObject({
      point: WirePointSchema,
    }),
  }),

  z.strictObject({
    ScanState: z.strictObject({
      state: ScanStateSchema,
      scan_time: z.number(),
    }),
  }),
]);

export type LidarEvent = z.infer<typeof LidarEventSchema>;

export const LidarCommandSchema = z.union([
  z.strictObject({
    Roi: z.strictObject({
      min: PointSchema,
      max: PointSchema,
    }),
  }),

  z.strictObject({ StartScan: z.strictObject({}) }),
  z.strictObject({ StopScan: z.strictObject({}) }),
  z.strictObject({ Test: z.strictObject({}) }),

  z.strictObject({
    SetStep: z.strictObject({
      step: z.number().int().min(1).max(180),
    }),
  }),

  z.strictObject({
    ChangeMotorAngle: z.strictObject({
      id: z.string(),
      step: z.number().int().min(-90).max(90),
    }),
  }),

  z.strictObject({
    MovePos: z.strictObject({
      p: PointSchema,
    }),
  }),
]);

export type LidarCommand = z.infer<typeof LidarCommandSchema>;
