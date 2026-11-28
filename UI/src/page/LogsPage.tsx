import { LogViewer } from "@/components/LogViewer";
import { WorkspaceHeading } from "@/components/WorkspaceHeading";

export default function LogsPage() {
  return (
    <main className="space-y-6">
      <WorkspaceHeading eyebrow="Diagnostics" title="Logs" description="Registration, system messages, and module activity. Times show receipt on this computer." />
      <LogViewer />
    </main>
  );
}
