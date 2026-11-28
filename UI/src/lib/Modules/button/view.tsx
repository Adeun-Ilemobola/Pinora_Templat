import { ParentControlledState } from "@/components/ParentControlledState";
import { Badge } from "@/components/ui/badge";
import { CircleDot } from "lucide-react";
import { type StoreApi } from "zustand/vanilla";
import { useStore } from "zustand";
import { useModuleFront } from "../../Modulefront";
import { useActivityFlash } from "@/hooks/use-activity-flash";
import { ModuleCard } from "@/components/ModuleCard";
import { ButtonModule } from "./store";

export const RegisteredButtonView = ({ moduleId }: { moduleId: string }) => {
  const store = useModuleFront((state) => state.ModuleRegistry[moduleId]);
  if (!store || store.getState().kind !== "Button") return null;
  return <ButtonControls moduleStore={store as StoreApi<ButtonModule>} />;
};

function ButtonControls({
  moduleStore,
}: {
  moduleStore: StoreApi<ButtonModule>;
}) {
  const hasParent = useStore(moduleStore, (s) => s.hasParent);
  const id = useStore(moduleStore, (s) => s.id);
  const lookUpId = useStore(moduleStore, (s) => s.look_up_id);
  const state = useStore(moduleStore, (s) => s.state);
  const active = useActivityFlash(state.clickCount);

  return (
    <ModuleCard type="Button" name={lookUpId} id={id}>
      <div className="space-y-5">
        {hasParent && <ParentControlledState />}
        <div className="flex items-center justify-between gap-3">
          <p className="text-xs uppercase tracking-widest text-muted-foreground">
            Physical input
          </p>
          <Badge variant="outline">Read only</Badge>
        </div>
        <div
          className={`flex items-center gap-4 rounded-xl border p-5 motion-safe:transition-colors ${active ? "border-primary/50 bg-primary/10" : "bg-muted/30"}`}
        >
          <div
            aria-hidden="true"
            className={`flex size-14 shrink-0 items-center justify-center rounded-full border-4 border-border ${active ? "bg-primary/15" : "bg-card"}`}
          >
            <CircleDot className="size-6 text-muted-foreground" />
          </div>
          <div>
            <p className="font-heading text-lg font-semibold">
              {active ? "Input received" : "Monitoring input"}
            </p>
            <p className="text-xs text-muted-foreground">
              Pressed / released: unavailable
            </p>
          </div>
        </div>
        <div className="flex items-baseline justify-between gap-3">
          <span className="text-sm text-muted-foreground">Observed events</span>
          <span className="telemetry-value font-mono text-3xl tabular-nums">
            {state.clickCount}
          </span>
        </div>
        <p className="text-xs leading-relaxed text-muted-foreground">
          The device reports input events without a pressed or released value.
        </p>
      </div>
    </ModuleCard>
  );
}
