import type { ReactNode } from "react";

export function WorkspaceHeading({ eyebrow, title, description, children }: {
  eyebrow: string;
  title: string;
  description: string;
  children?: ReactNode;
}) {
  return (
    <header className="flex flex-wrap items-end justify-between gap-4 py-2">
      <div className="max-w-2xl">
        <p className="mb-2 text-[10px] font-medium uppercase tracking-[0.18em] text-muted-foreground">{eyebrow}</p>
        <h1 className="font-heading text-3xl font-light tracking-tight sm:text-[2.75rem]">{title}</h1>
        <p className="mt-2 text-sm leading-relaxed text-muted-foreground">{description}</p>
      </div>
      {children}
    </header>
  );
}
