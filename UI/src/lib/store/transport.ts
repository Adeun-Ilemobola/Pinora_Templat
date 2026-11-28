// The transport service: connection lifecycle and Tauri listeners (audit Phase 2D
// split). IPC command and event names are contracts with the Tauri backend (C-06,
// C-07).
//
// Incoming espState lines have been validated as Rust ProtocolMessages by the backend
// (all transports since Phase 1C); here they are validated again with the Zod
// ProtocolMessageSchema (Phase 2A, PIN-TPL-007). Non-protocol lines arrive on
// espConsole.
//
// Rediscovery (Phase 2A, PIN-TPL-012): device state and logs are cleared before a
// transport starts, and Rediscover is sent once it is connected, so the device
// re-sends its snapshot, registrations and current state on every transport.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { DeviceAuthSchema } from "../auth";
import { requestRediscovery } from "../IncomingCommand";
import { ProtocolMessageSchema } from "../protocol/message";
import { emptyDeviceState, type Slice, type TransportSlice, type WifiListenerStatus } from "./types";

/** Sends Rediscover; a failure is logged, the boot-time registrations still apply. */
function rediscover() {
  requestRediscovery().catch((error) => console.warn("Rediscovery request failed:", error));
}

export const createTransportSlice: Slice<TransportSlice> = (set, get) => {
  // Coalesces concurrent InitializeListeners calls (e.g. React.StrictMode double mount)
  // and tracks a generation so a Disconnect during setup cleans up late listeners.
  let listenerInit: Promise<void> | null = null;
  let listenerEpoch = 0;

  /** Starts a new session: no old device state, no old logs. */
  const freshSession = () => {
    get().clearLogs();
    set(emptyDeviceState());
  };
  const removeListeners = () => {
    listenerEpoch += 1;
    listenerInit = null;
    get().UnlistenFnArr.forEach((unlisten) => unlisten());
    set({ UnlistenFnArr: [] });
  };

  return {
    PortStat: "Disconnected",
    TransportMode: null,
    PortError: null,
    PortState: { name: "", rate: 0 },
    WifiPort: null,
    UnlistenFnArr: [],

    Connect: async (portName: string, rate: number) => {
      await get().Disconnect();
      // Cleared before the port opens: clearing after it (before Phase 2A) could drop
      // registrations that arrived in between.
      freshSession();
      set({ TransportMode: "Serial", PortError: null });
      await get().InitializeListeners();
      try {
        await invoke("start_port", { name: portName, rate });
        set({ PortError: null, PortStat: "Connected", PortState: { name: portName, rate } });
        rediscover();
      } catch (error) {
        console.error("Connection error:", error);
        removeListeners();
        set({ PortStat: "Error", PortError: String(error), TransportMode: null });
      }
    },

    ConnectWifi: async (port: number) => {
      await get().Disconnect();
      freshSession();
      set({ TransportMode: "Wi-Fi", PortStat: "Listening", PortError: null });
      await get().InitializeListeners();
      try {
        await invoke("start_wifi_listener", { port });
        set({ WifiPort: port });
      } catch (error) {
        removeListeners();
        set({ PortStat: "Error", PortError: String(error), TransportMode: null });
        throw error;
      }
    },

    ConnectBluetooth: async (portName: string) => {
      await get().Disconnect();
      freshSession();
      set({ TransportMode: "Bluetooth", PortStat: "Disconnected", PortError: null });
      await get().InitializeListeners();
      try {
        await invoke("start_bluetooth_port", { name: portName });
        set({ PortStat: "Connected", PortState: { name: portName, rate: 115200 } });
        rediscover();
      } catch (error) {
        removeListeners();
        set({ PortStat: "Error", PortError: String(error), TransportMode: null });
        throw error;
      }
    },

    RefreshWifiStatus: async () => {
      let status = await invoke<WifiListenerStatus>("get_wifi_listener_status");
      if (status.listening && get().UnlistenFnArr.length === 0) {
        await get().InitializeListeners();
        status = await invoke<WifiListenerStatus>("get_wifi_listener_status");
      }
      set({ WifiPort: status.port });
      if (status.listening) {
        set({
          TransportMode: "Wi-Fi",
          PortStat: status.connected ? "Connected" : "Listening",
          PortError: null,
        });
      }
    },

    Disconnect: async () => {
      set(emptyDeviceState());
      const results = await Promise.allSettled([
        invoke("stop_port"),
        invoke("stop_wifi_listener"),
      ]);
      const rejected = results
        .filter((result): result is PromiseRejectedResult => result.status === "rejected")
        .map((result) => String(result.reason));
      if (rejected.length > 0) {
        console.error("Disconnection error:", rejected.join("; "));
        set({
          PortStat: "Error",
          TransportMode: null,
          PortError: rejected.join("; "),
          PortState: { name: "", rate: 0 },
        });
      } else {
        set({
          PortStat: "Disconnected",
          TransportMode: null,
          PortError: null,
          PortState: { name: "", rate: 0 },
        });
      }
      removeListeners();
    },

    InitializeListeners: async () => {
      if (get().UnlistenFnArr.length > 0) return;
      if (listenerInit) return listenerInit;

      const epoch = listenerEpoch;
      const setup = (async () => {
        const registered: UnlistenFn[] = [];
        const add = async <T,>(
          eventName: string,
          handler: (event: { payload: T }) => void,
        ) => {
          const unlisten = await listen<T>(eventName, handler);
          registered.push(unlisten);
        };

        try {
          await add<string>("espState", (event) => {
            const payload = event.payload.trim();
            if (!payload) return;
            // Pinora protocol messages are JSON objects.
            if (!payload.startsWith("{")) {
              console.debug("ESP:", payload);
              return;
            }
            let message: unknown;
            try {
              message = JSON.parse(payload);
            } catch (error) {
              console.error("Malformed JSON:", payload, error);
              return;
            }
            const parsed = ProtocolMessageSchema.safeParse(message);
            if (!parsed.success) {
              // Tauri accepted it, so the Zod schemas lag the Rust protocol crate.
              console.error(
                "Message does not match the protocol schema:",
                message,
                parsed.error.issues,
              );
              return;
            }
            try {
              get().HandleEvent(parsed.data);
            } catch (error) {
              console.error("Failed to handle Pinora message:", message, error);
            }
          });
          // Non-protocol COM lines (firmware console output, malformed JSON), since Phase 1C.
          await add<string>("espConsole", (event) => {
            const line = event.payload.trim();
            if (line) console.debug("ESP:", line);
          });
          await add<string>("wifiConnection", (event) => {
            if (get().TransportMode !== "Wi-Fi") return;
            if (event.payload === "Connected") {
              set({ PortStat: "Connected" });
              rediscover();
            } else {
              set({ PortStat: "Listening", ...emptyDeviceState() });
            }
          });
          await add<string>("bluetoothConnection", (event) => {
            if (get().TransportMode === "Bluetooth" && event.payload === "Disconnected") {
              removeListeners();
              set({
                PortStat: "Error",
                TransportMode: null,
                PortError: "Bluetooth SPP connection was lost. Reconnect to resume.",
                ...emptyDeviceState(),
              });
            }
          });
          // Added in Phase 2A: before, a USB disconnect was not reported (PIN-TPL-012).
          await add<string>("serialConnection", (event) => {
            if (get().TransportMode === "Serial" && event.payload === "Disconnected") {
              removeListeners();
              set({
                PortStat: "Error",
                TransportMode: null,
                PortError: "USB serial connection was lost. Reconnect to resume.",
                ...emptyDeviceState(),
              });
            }
          });
          await add<unknown>("deviceAuth", (event) => {
            const parsed = DeviceAuthSchema.safeParse(event.payload);
            if (!parsed.success) {
              console.error("Unexpected deviceAuth payload:", event.payload, parsed.error.issues);
              return;
            }
            set({ DeviceAuth: parsed.data, PairingError: null });
          });
        } catch (error) {
          registered.forEach((unlisten) => unlisten());
          throw error;
        }

        // If Disconnect ran while `listen()` calls were awaiting, immediately tear down.
        if (epoch !== listenerEpoch) {
          registered.forEach((unlisten) => unlisten());
          return;
        }
        set({ UnlistenFnArr: registered });
      })();

      listenerInit = setup;
      try {
        await setup;
      } finally {
        if (listenerInit === setup) listenerInit = null;
      }
    },
  };
};
