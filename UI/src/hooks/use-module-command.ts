import { useCallback, useRef, useState } from "react";
import { canSendCommands } from "@/lib/auth";
import { useModuleFront } from "@/lib/Modulefront";

/** Shared write-eligibility, in-flight locking, and local error feedback for module controls. */
export function useModuleCommand(hasParent = false) {
  const portStat = useModuleFront((s) => s.PortStat);
  const transport = useModuleFront((s) => s.TransportMode);
  const auth = useModuleFront((s) => s.DeviceAuth);
  const eligibility = canSendCommands(portStat, transport, auth);

  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);

  const canWrite = !hasParent && eligibility.allowed;
  const disabled = !canWrite || sending;

  const run = useCallback(
    async (action: () => Promise<unknown>): Promise<boolean> => {
      if (!canWrite || inFlight.current) return false;
      inFlight.current = true;
      setSending(true);
      setError(null);
      try {
        await action();
        return true;
      } catch (err) {
        setError(String(err));
        return false;
      } finally {
        inFlight.current = false;
        setSending(false);
      }
    },
    [canWrite],
  );

  return {
    connected: portStat === "Connected",
    canWrite,
    blockedReason: hasParent || portStat !== "Connected" ? null : eligibility.reason,
    sending,
    disabled,
    error,
    setError,
    run,
  };
}
