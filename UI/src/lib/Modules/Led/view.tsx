import { ParentControlledState } from "@/components/ParentControlledState";
import { StoreApi } from "zustand/vanilla";
import { useEffect, useRef, useState } from "react";
import { useStore } from "zustand";
import { useModuleFront } from "../../Modulefront";
import { useModuleCommand } from "@/hooks/use-module-command";
import { ModuleCard } from "@/components/ModuleCard";
import { Slider } from "@/components/ui/slider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { LedModule } from "./store";

export const RegisteredLedView = ({ moduleId }: { moduleId: string }) => {
  const store = useModuleFront((state) => state.ModuleRegistry[moduleId]);
  if (!store || store.getState().kind !== "Led") return null;
  return <LedControls led={store as StoreApi<LedModule>} />;
};

function LedControls({ led }: { led: StoreApi<LedModule> }) {
  const hasParent = useStore(led, (state) => state.hasParent);
  const ledId = useStore(led, (state) => state.id);
  const lookUpId = useStore(led, (state) => state.look_up_id);
  const value = useStore(led, (state) => state.state);
  const toggle = useStore(led, (state) => state.toggle);
  const setBrightness = useStore(led, (state) => state.setBrightness);
  const { connected, blockedReason, disabled, error, run } = useModuleCommand(hasParent);

  const [draft, setDraft] = useState(value ?? 0);
  const dragging = useRef(false);
  useEffect(() => {
    if (!dragging.current) setDraft(value ?? 0);
  }, [value]);

  return (
    <ModuleCard type="LED" name={lookUpId} id={ledId}>
      <div className="space-y-5">
        {hasParent && <ParentControlledState />}
        <div className="telemetry-panel flex items-center justify-between">
          <div>
            <p className="text-xs text-muted-foreground">Reported brightness</p>
            <p className="telemetry-value mt-2 font-heading text-4xl font-light tabular-nums">
              {value ?? "—"}
              {value !== null && (
                <span className="ml-1 text-sm text-muted-foreground">%</span>
              )}
            </p>
          </div>
          <Badge variant={value !== null && value > 0 ? "secondary" : "outline"}>
            {value === null ? "Unknown" : value > 0 ? "On" : "Off"}
          </Badge>
        </div>
        {/* Commit once per gesture; device events remain the source of reported state. */}
        <div className="space-y-3">
          <div className="flex justify-between text-xs text-muted-foreground">
            <span>Set brightness</span>
            <span>{draft}%</span>
          </div>
          <Slider
            thumbLabel={`Brightness for LED ${lookUpId || ledId}`}
            min={0}
            max={100}
            step={1}
            value={[draft]}
            disabled={disabled}
            onValueChange={(v) => {
              dragging.current = true;
              setDraft(Array.isArray(v) ? v[0] : v);
            }}
            onValueCommitted={(v) => {
              dragging.current = false;
              const next = Array.isArray(v) ? v[0] : v;
              setDraft(next);
              void run(() => setBrightness(next));
            }}
          />
        </div>
        <Button
          className="w-full"
          variant="outline"
          disabled={disabled}
          onClick={() => void run(toggle)}
        >
          Toggle LED
        </Button>
        {!connected && (
          <p className="text-xs text-muted-foreground">
            Disconnected · Showing last reported brightness
          </p>
        )}
        {blockedReason && (
          <p className="text-xs text-muted-foreground">{blockedReason}</p>
        )}
        {error && (
          <p role="alert" className="break-words text-sm text-destructive">
            {error}
          </p>
        )}
      </div>
    </ModuleCard>
  );
}
