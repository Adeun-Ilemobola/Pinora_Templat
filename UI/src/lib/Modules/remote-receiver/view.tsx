import { ParentControlledState } from "@/components/ParentControlledState";
import { Badge } from "@/components/ui/badge";
import { Radio } from "lucide-react";
import { type StoreApi } from "zustand/vanilla";
import { useStore } from "zustand";
import { useModuleFront } from "../../Modulefront";
import { useActivityFlash } from "@/hooks/use-activity-flash";
import { ModuleCard } from "@/components/ModuleCard";
import { RemoteReceiverModule } from "./store";

export const RegisteredRemoteReceiverView = ({
  moduleId,
}: {
  moduleId: string;
}) => {
  const store = useModuleFront((state) => state.ModuleRegistry[moduleId]);
  if (!store || store.getState().kind !== "RemoteReceiver") return null;
  return (
    <RemoteReceiverControls
      moduleStore={store as StoreApi<RemoteReceiverModule>}
    />
  );
};

function RemoteReceiverControls({
  moduleStore,
}: {
  moduleStore: StoreApi<RemoteReceiverModule>;
}) {
  const hasParent = useStore(moduleStore, (s) => s.hasParent);
  const id = useStore(moduleStore, (s) => s.id);
  const lookUpId = useStore(moduleStore, (s) => s.look_up_id);
  const state = useStore(moduleStore, (s) => s.state);
  const active = useActivityFlash(state.clickCount);

  return (
    <ModuleCard type="Remote receiver" name={lookUpId} id={id}>
      <div className="space-y-5">
        {hasParent && <ParentControlledState />}
        <div className="flex items-center justify-between gap-3">
          <p className="flex items-center gap-2 text-xs uppercase tracking-widest text-muted-foreground">
            <Radio className="size-3.5" />
            Last input
          </p>
          <Badge variant="outline">Read only</Badge>
        </div>
        <div
          className={`flex min-h-32 items-center justify-center rounded-xl border px-4 py-5 text-center motion-safe:transition-colors ${active ? "border-primary/50 bg-primary/10" : "border-border bg-muted/30"}`}
        >
          <span className="break-words font-heading text-2xl font-semibold">
            {state.key
              ? state.key.replace(/([a-z])([A-Z])/g, "$1 $2")
              : "Awaiting input"}
          </span>
        </div>
        <div className="flex items-baseline justify-between">
          <span className="text-sm text-muted-foreground">Received events</span>
          <span className="telemetry-value font-mono text-3xl tabular-nums">
            {state.clickCount}
          </span>
        </div>
        <p className="text-xs text-muted-foreground">
          Latest received key · Physical remote input
        </p>
      </div>
    </ModuleCard>
  );
}
