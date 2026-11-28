import { ParentControlledState } from "@/components/ParentControlledState";
import { StoreApi } from "zustand/vanilla";
import { ModuleCard } from "@/components/ModuleCard";
import { useStore } from "zustand";
import { useModuleFront } from "../../Modulefront";
import { useModuleCommand } from "@/hooks/use-module-command";
import { PivotSlider } from "@/components/PivotSlider";
import { ServoModule } from "./store";

export const RegisteredServoView = ({ moduleId }: { moduleId: string }) => {
  const store = useModuleFront((state) => state.ModuleRegistry[moduleId]);
  if (!store || store.getState().kind !== "Servo") return null;
  return <ServoControls servo={store as StoreApi<ServoModule>} />;
};

function ServoControls({ servo }: { servo: StoreApi<ServoModule> }) {
  const hasParent = useStore(servo, (s) => s.hasParent);
  const servoId = useStore(servo, (state) => state.id);
  const lookUpId = useStore(servo, (state) => state.look_up_id);
  const state = useStore(servo, (state) => state.state);
  const setAngle = useStore(servo, (state) => state.setAngle);
  const { connected, blockedReason, disabled, error, run } = useModuleCommand(hasParent);

  return (
    <ModuleCard type="Servo" name={lookUpId} id={servoId}>
      <div className="space-y-5">
        {hasParent && <ParentControlledState />}
        <div className="telemetry-panel">
          <p className="text-xs uppercase tracking-widest text-muted-foreground">
            Reported angle
          </p>
          <p className="telemetry-value mt-2 break-words font-heading text-4xl font-light tabular-nums">
            {state.Angle === null ? "Not reported" : state.Angle.toFixed(1)}
            {state.Angle !== null && (
              <span className="ml-1 text-xl text-muted-foreground">°</span>
            )}
          </p>
        </div>
        <PivotSlider
          value={state.Angle ?? 0}
          label="Set angle"
          min={-90}
          max={90}
          pivot={0}
          step={1}
          onValueChange={(angle) => void run(() => setAngle(angle))}
          disabled={disabled}
          formatValue={(value) => `${value}°`}
          showValue
        />
        <div className="flex justify-between text-xs tabular-nums text-muted-foreground">
          <span>-90°</span>
          <span>0° · Center</span>
          <span>+90°</span>
        </div>
        <p className="text-xs text-muted-foreground">
          {!connected
            ? "Disconnected · Showing last reported angle"
            : blockedReason ?? "Angle updates when the device reports."}
        </p>
        {error && (
          <p role="alert" className="break-words text-sm text-destructive">
            {error}
          </p>
        )}
      </div>
    </ModuleCard>
  );
}
