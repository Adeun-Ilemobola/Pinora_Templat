import { z } from "zod";

const i32 = z.number().int().min(-2_147_483_648).max(2_147_483_647);

export const ServoEventSchema = z.union([
  z.strictObject({
    GetAngle: z.strictObject({
      angle: i32,
    }),
  }),

  z.strictObject({
    GetMinPivot: z.strictObject({
      min_pivot: i32,
    }),
  }),

  z.strictObject({
    GetMaxPivot: z.strictObject({
      max_pivot: i32,
    }),
  }),

  z.strictObject({
    GetOffset: z.strictObject({
      angle: i32,
    }),
  }),
]);

export type ServoEvent = z.infer<typeof ServoEventSchema>;

export const ServoCommandSchema = z.union([
  z.strictObject({
    SetAngle: z.strictObject({
      angle: i32,
    }),
  }),

  z.strictObject({
    SetMinPivot: z.strictObject({
      min_pivot: i32,
    }),
  }),

  z.strictObject({
    SetMaxPivot: z.strictObject({
      max_pivot: i32,
    }),
  }),
]);

export type ServoCommand = z.infer<typeof ServoCommandSchema>;
