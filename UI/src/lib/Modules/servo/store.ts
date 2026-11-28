import { StoreApi, createStore } from "zustand/vanilla";
import { IncomingCommand } from "../../IncomingCommand";
import { ServoEvent } from "./schema";

type ServoInstance = {
  hasParent: boolean;
  id: string;
  kind: "Servo";
  look_up_id: string;
  /** `null` until the device reports it: a servo's position is unknown before its first move. */
  state: {
    MinPivot: number | null;
    MaxPivot: number | null;
    Offset: number | null;
    Angle: number | null;
  };
};

export interface ServoModule extends ServoInstance {
  setAngle: (v: number) => Promise<unknown>;
  setMinPivot: (v: number) => Promise<unknown>;
  setMaxPivot: (v: number) => Promise<unknown>;
  handleEvent: (event: ServoEvent) => void;
}

export function createServo(hasParent: boolean, id: string, look_up_id: string): StoreApi<ServoModule> {
  return createStore<ServoModule>((set, get) => ({
    hasParent,
    kind: "Servo",
    state: {
      MinPivot: null,
      MaxPivot: null,
      Offset: null,
      Angle: null,
    },
    look_up_id,
    id,

    setAngle: (v) =>
      IncomingCommand({
        id,
        command: {
          Servo: {
            SetAngle: { angle: v },
          },
        },
      }),
    setMinPivot: (v) =>
      IncomingCommand({
        id,
        command: {
          Servo: {
            SetMinPivot: { min_pivot: v },
          },
        },
      }),
    setMaxPivot: (v) =>
      IncomingCommand({
        id,
        command: {
          Servo: {
            SetMaxPivot: { max_pivot: v },
          },
        },
      }),
    handleEvent: (event: ServoEvent) => {
      // Handle incoming events for the Servo module
      const [key, value] = Object.entries(event)[0];

      if (key === "GetAngle") {
        set({ state: { ...get().state, Angle: value.angle } });
      }
      if (key === "GetMinPivot") {
        set({ state: { ...get().state, MinPivot: value.min_pivot } });
      }
      if (key === "GetMaxPivot") {
        set({ state: { ...get().state, MaxPivot: value.max_pivot } });
      }
      if (key === "GetOffset") {
        set({ state: { ...get().state, Offset: value.angle } });
      }
    },
  }));
}
