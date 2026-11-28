import { ParentControlledState } from "@/components/ParentControlledState";
import { Badge } from "@/components/ui/badge";
import { useState } from "react";
import { Field, FieldLabel, FieldDescription } from "@/components/ui/field";
import { Separator } from "@/components/ui/separator";
import { ScanLine } from "lucide-react";
import { type StoreApi } from "zustand/vanilla";
import { useStore } from "zustand";
import { useModuleFront } from "../../Modulefront";
import { useModuleCommand } from "@/hooks/use-module-command";
import { useActivityFlash } from "@/hooks/use-activity-flash";
import { ModuleCard } from "@/components/ModuleCard";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RfidCommandSchema } from "./schema";
import { RfidModule } from "./store";

export const RegisteredRfidView = ({ moduleId }: { moduleId: string }) => {
  const store = useModuleFront((state) => state.ModuleRegistry[moduleId]);
  if (!store || store.getState().kind !== "Rfid") return null;
  return <RfidControls moduleStore={store as StoreApi<RfidModule>} />;
};
function RfidControls({ moduleStore }: { moduleStore: StoreApi<RfidModule> }) {
  const hasParent = useStore(moduleStore, (s) => s.hasParent);
  const id = useStore(moduleStore, (s) => s.id);
  const lookUpId = useStore(moduleStore, (s) => s.look_up_id);
  const state = useStore(moduleStore, (s) => s.state);
  const { connected, blockedReason, disabled, error, run } = useModuleCommand(hasParent);
  const [sent, setSent] = useState(false);
  const send = async (action: () => Promise<unknown>) => {
    setSent(false);
    if (await run(action)) setSent(true);
  };

  const readMode = useStore(moduleStore, (s) => s.readMode);
  const writeMode = useStore(moduleStore, (s) => s.writeMode);
  const writePayload = useStore(moduleStore, (s) => s.writePayload);
  const [payload, setPayload] = useState("");
  const bytes = payload
    .trim()
    .split(/[\s,]+/)
    .map(Number);
  const valid =
    /^(?:\d{1,3})(?:[\s,]+\d{1,3})*$/.test(payload.trim()) &&
    RfidCommandSchema.safeParse({ WritePayload: { data: bytes } }).success;
  const active = useActivityFlash(state.GetCard);
  return (
    <ModuleCard type="RFID" name={lookUpId} id={id}>
      <div className="space-y-5">
        {hasParent && <ParentControlledState />}
        <div className="flex items-center justify-between gap-3">
          <p className="text-xs uppercase tracking-widest text-muted-foreground">
            Last scanned tag
          </p>
          <Badge variant="outline">
            {state.GetMode ? `${state.GetMode.mode} mode` : "Mode unknown"}
          </Badge>
        </div>
        <div
          className={`rounded-xl border border-dashed p-5 motion-safe:transition-colors ${active ? "border-primary/50 bg-primary/10" : "bg-muted/30"}`}
        >
          <ScanLine
            aria-hidden="true"
            className="mb-3 size-6 text-primary"
          />
          <p className="break-all font-mono text-xl font-medium leading-relaxed">
            {state.GetCard?.card_uid || "No tag received"}
          </p>
          <p className="mt-2 text-xs text-muted-foreground">
            {state.GetCard
              ? "Last received UID · Presence is not reported"
              : "Present a tag to the reader"}
          </p>
        </div>
        {state.GetCard && (
          <div>
            <p className="mb-2 text-xs text-muted-foreground">Read payload</p>
            <p className="max-h-32 overflow-auto whitespace-pre-wrap break-all rounded-md bg-muted/40 p-3 font-mono text-xs">
              {state.GetCard.card_data || "Empty payload"}
            </p>
          </div>
        )}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-xs text-muted-foreground">
            Last write result
          </span>
          <Badge
            variant={
              state.GetWriteState?.state === "Bad" ? "destructive" : "outline"
            }
          >
            {state.GetWriteState?.state === "Good"
              ? "Succeeded"
              : state.GetWriteState?.state === "Bad"
                ? "Failed"
                : "Not reported"}
          </Badge>
        </div>
        {state.GetWriteState?.info && (
          <p className="break-words text-xs text-muted-foreground">
            {state.GetWriteState.info}
          </p>
        )}
        <Separator />
        <div className="grid grid-cols-2 gap-2">
          <Button
            className="min-h-9"
            variant="outline"
            disabled={disabled}
            onClick={() => void send(readMode)}
          >
            Read mode
          </Button>
          <Button
            className="min-h-9"
            variant="outline"
            disabled={disabled}
            onClick={() => void send(writeMode)}
          >
            Write mode
          </Button>
        </div>
        <Field>
          <FieldLabel htmlFor={`${id}-payload`}>Write payload</FieldLabel>
          <Input
            id={`${id}-payload`}
            className="min-h-9 font-mono"
            placeholder="04 162 60 145"
            value={payload}
            onChange={(e) => setPayload(e.target.value)}
            disabled={disabled}
            aria-describedby={`${id}-payload-help`}
          />
          <FieldDescription id={`${id}-payload-help`}>
            Decimal bytes (0–255), separated by spaces or commas. Queued for
            writing when a tag is presented.
          </FieldDescription>
          <Button
            className="min-h-9"
            disabled={disabled || !valid}
            onClick={() => void send(() => writePayload(bytes))}
          >
            Queue write payload
          </Button>
        </Field>
        {!connected && (
          <p className="text-xs text-muted-foreground">
            Disconnected · Showing last reported values
          </p>
        )}
        {blockedReason && (
          <p className="text-xs text-muted-foreground">{blockedReason}</p>
        )}
        {sent && (
          <p role="status" className="text-xs text-muted-foreground">
            Command sent. Readings update when the device reports.
          </p>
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
