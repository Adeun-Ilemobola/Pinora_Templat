import type { ReactNode } from "react";
import { Activity, CircleDot, CircuitBoard, Lightbulb, MoveHorizontal, Radio, RotateCw, ScanLine, SlidersHorizontal, type LucideIcon } from "lucide-react";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
} from "@/components/ui/card";

const moduleIcons: Record<string, LucideIcon> = {
  Button: CircleDot, LED: Lightbulb, IMU: Activity, Rangefinder: MoveHorizontal,
  "Remote receiver": Radio, RFID: ScanLine, Servo: SlidersHorizontal, Stepper: RotateCw,
};
export function ModuleCard({
  type,
  name,
  id,
  children,
}: {
  type: string;
  name?: string;
  id: string;
  children: ReactNode;
}) {
  const Icon = moduleIcons[type] ?? CircuitBoard;
  return (
    <Card className="module-card min-w-0" data-module-type={type}>
      <CardHeader className="relative pr-16">
        <span className="absolute right-5 top-0 flex size-9 items-center justify-center rounded-full border border-border/60 bg-muted/40 text-muted-foreground">
          <Icon className="size-4" aria-hidden="true" />
        </span>
        <CardTitle className="break-words text-base">
          {name ? `${type} · ${name}` : type}
        </CardTitle>
        <CardDescription className="mt-1 break-all font-mono text-[10px]">
          ID · {id}
        </CardDescription>
      </CardHeader>
      <CardContent>{children}</CardContent>
    </Card>
  );
}
