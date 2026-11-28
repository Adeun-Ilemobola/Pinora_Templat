import { RegisteredButtonView } from "@/lib/Modules/button";
import { TransportForm } from "@/components/TransportForm";
import { Esp32StatsCard } from "@/components/Esp32StatsCard";
import { DeviceSecurityCard } from "@/components/DeviceSecurityCard";
import { Card, CardContent } from "@/components/ui/card";
import { useModuleFront } from "@/lib/Modulefront";
import { RegisteredLedView } from "@/lib/Modules/Led";
import { RegisteredImuView } from "@/lib/Modules/imu";
import { RegisteredRangefinderView } from "@/lib/Modules/rangefinder";
import { RegisteredRemoteReceiverView } from "@/lib/Modules/remote-receiver";
import { RegisteredRfidView } from "@/lib/Modules/rfid";
import { RegisteredServoView } from "@/lib/Modules/servo";
import { RegisteredStepperView } from "@/lib/Modules/stepper";
import { Cable, CircuitBoard } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { WorkspaceHeading } from "@/components/WorkspaceHeading";
import { WorkspaceEmptyState } from "@/components/WorkspaceEmptyState";

export default function Dashboard() {
  const registry = useModuleFront((state) => state.ModuleRegistry);
  const connected = useModuleFront((state) => state.PortStat === "Connected");
  // Registry replacement triggers discovery; each LED subscribes to its own store.
  

 
  // The LiDAR has its own page, and modules with a parent are shown by that parent.
  const otherModules = Object.entries(registry).filter(([, store]) => {
    const module = store.getState();
    return module.kind !== "Lidar" && !module.hasParent;
  });
  const moduleCount = otherModules.length;

  return (
    <>
      <WorkspaceHeading eyebrow="Control center" title="Dashboard" description="A clear view of your hardware. Connect, monitor, and control.">
        <Badge variant="outline" className="gap-2 bg-card px-3 py-1.5">
          <span className={`size-1.5 rounded-full ${connected ? "bg-success" : "bg-muted-foreground"}`} />
          {connected ? "Device connected" : "No device connected"}
        </Badge>
      </WorkspaceHeading>
      <div className="grid items-stretch gap-5 lg:grid-cols-2">
        <TransportForm />
        <Esp32StatsCard />
      </div>
      <DeviceSecurityCard />
      <section className="space-y-4" aria-labelledby="modules-heading">
        <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
          <div>
            <h2 id="modules-heading" className="flex items-center gap-2.5 font-heading text-xl font-normal">
              Modules <Badge variant="secondary">{connected ? moduleCount : 0}</Badge>
            </h2>
            <p className="mt-1 text-xs text-muted-foreground">Dedicated controls for every registered module.</p>
          </div>
          <span className="flex items-center gap-1.5 text-[10px] uppercase tracking-widest text-muted-foreground">
            <CircuitBoard className="size-3.5" /> Device registry
          </span>
        </div>
        {connected && moduleCount ? (
          <>
            <div className="grid items-start gap-5 md:grid-cols-2 2xl:grid-cols-3">
              {otherModules.map(([id, store]) => {
                switch (store.getState().kind) {
                  case "Button":
                    return <RegisteredButtonView key={id} moduleId={id} />;
                  case "Led":
                    return <RegisteredLedView key={id} moduleId={id} />;
                  case "Imu":
                    return <RegisteredImuView key={id} moduleId={id} />;
                  case "Rangefinder":
                    return <RegisteredRangefinderView key={id} moduleId={id} />;
                  case "RemoteReceiver":
                    return <RegisteredRemoteReceiverView key={id} moduleId={id} />;
                  case "Rfid":
                    return <RegisteredRfidView key={id} moduleId={id} />;
                  case "Servo":
                    return <RegisteredServoView key={id} moduleId={id} />;
                  case "StepperMotor":
                    return <RegisteredStepperView key={id} moduleId={id} />;
                  default:
                    return null;
                }
              })}
             
            </div>
          </>
        ) : (
          <Card className="border-dashed">
            <CardContent>
              <WorkspaceEmptyState
                as="h3"
                icon={connected ? CircuitBoard : Cable}
                title={connected ? "Discovering your modules" : "Your workspace starts here"}
                description={connected ? "Waiting for module registration from your device." : "Connect a device above. Its registered modules and controls will appear here."}
              />
            </CardContent>
          </Card>
        )}
      </section>
    </>
  );
}
