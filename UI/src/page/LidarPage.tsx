import { LidarView } from "@/lib/Modules/lidar";
import { useModuleFront } from "@/lib/Modulefront";
import { Radar } from "lucide-react";
import { Card, CardContent } from "@/components/ui/card";
import { WorkspaceHeading } from "@/components/WorkspaceHeading";
import { WorkspaceEmptyState } from "@/components/WorkspaceEmptyState";

export default function LidarPage() {
  // Found by kind, so the page does not depend on what the firmware named the LiDAR.
  const lookUpId = useModuleFront((state) => {
    const entry = Object.entries(state.LookUpId).find(
      ([, id]) => state.ModuleRegistry[id]?.getState().kind === "Lidar",
    );
    return entry?.[0] ?? null;
  });
  if (!lookUpId) {
    return (
      <main className="space-y-7">
        <WorkspaceHeading eyebrow="Spatial workspace" title="LiDAR" description="Scan coverage, inspect range samples, and configure the region of interest." />
        <Card><CardContent>
          <WorkspaceEmptyState icon={Radar} title="Ready for a new perspective" description="No LiDAR has registered. Enable it in the firmware and connect the device to open your scan workspace." />
        </CardContent></Card>
      </main>
    );
  }
  return (
    <LidarView
      id={lookUpId}
      servoX_id="servo_x"
      servoY_id="servo_y"
      range_id="rangefinder"
    />
  );
}
