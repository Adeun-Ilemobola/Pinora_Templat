import { createStore, StoreApi } from "zustand/vanilla";
import { IncomingCommand } from "../../IncomingCommand";
import { LedEvent } from "./schema";

type LedInstance = {
  id: string;
  kind: "Led";
  /** Reported brightness; `null` until the device reports it (Phase 2A, PIN-TPL-012). */
  state: number | null;
  look_up_id: string;
  hasParent: boolean;
};

export interface LedModule extends LedInstance {
  toggle: () => Promise<unknown>;
  setBrightness: (v: number) => Promise<unknown>;
  handleEvent: (event: LedEvent) => void;
}

export function createLed(
  hasParent: boolean,
  id: string,
  look_up_id: string,
): StoreApi<LedModule> {
  return createStore<LedModule>((set) => ({
    hasParent,
    id,
    kind: "Led",
    state: null,
    look_up_id,
    toggle: () =>
      IncomingCommand({
        id,
        command: {
          Led: {
            Toggle: {},
          },
        },
      }),
    setBrightness: (v) =>
      IncomingCommand({
        id,
        command: {
          Led: {
            SetState: { state: v },
          },
        },
      }),
    handleEvent: (event: LedEvent) => {
      const [key, value] = Object.entries(event)[0];
      if (key === "Brightness") {
        set({ state: value.level });
      }
    },
  }));
}
