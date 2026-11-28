import { z } from "zod";

import { RegistrationSchema } from "./registration";
import { EventPackageSchema } from "./event";
import { SystemInfoSchema } from "./system";

export const ProtocolMessageSchema = z.union([
  z.strictObject({
    Registration: RegistrationSchema,
  }),

  z.strictObject({
    ModuleEvent: EventPackageSchema,
  }),

  z.strictObject({
    System: SystemInfoSchema,
  }),
]);

export type ProtocolMessage = z.infer<typeof ProtocolMessageSchema>;
