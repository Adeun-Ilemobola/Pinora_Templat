import type { LucideIcon } from "lucide-react";

export function WorkspaceEmptyState({ icon: Icon, title, description }: {
  icon: LucideIcon;
  title: string;
  description: string;
}) {
  return (
    <div className="workspace-empty flex flex-col items-center justify-center px-5 py-10 text-center">
      <div className="mb-5 flex size-14 items-center justify-center rounded-full border border-border bg-muted/40 text-muted-foreground">
        <Icon className="size-6" strokeWidth={1.5} aria-hidden="true" />
      </div>
      <h3 className="font-heading text-base font-normal">{title}</h3>
      <p className="mt-2 max-w-sm text-sm leading-relaxed text-muted-foreground">{description}</p>
    </div>
  );
}
