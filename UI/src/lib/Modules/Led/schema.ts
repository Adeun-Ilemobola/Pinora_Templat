import { z } from "zod";

const u32 = z.number().int().min(0).max(4_294_967_295);

export const LedEventSchema = z.union([
  z.strictObject({
    Brightness: z.strictObject({
      level: u32,
    }),
  }),
]);

export type LedEvent = z.infer<typeof LedEventSchema>;

export const LedCommandSchema = z.union([
  z.strictObject({
    SetState: z.strictObject({
      state: u32,
    }),
  }),

  z.strictObject({
    Toggle: z.strictObject({}),
  }),
]);

export type LedCommand = z.infer<typeof LedCommandSchema>;
