import { cn } from "../../lib/utils";

export interface StatusPillProps {
  status: "connected" | "offline" | "syncing" | "error";
  label: string;
  className?: string;
}

export function StatusPill({ status, label, className }: StatusPillProps) {
  const indicatorColor = {
    connected: "bg-[var(--color-ok)]",
    offline: "bg-[var(--color-muted)]",
    syncing: "bg-[var(--color-accent)]",
    error: "bg-[var(--color-danger)]",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-2 px-2.5 py-1 rounded-[2px] bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink)] select-none",
        className,
      )}
    >
      <span
        aria-hidden="true"
        className={cn("w-1.5 h-1.5 rounded-full inline-block shrink-0", indicatorColor[status])}
      />
      <span className="font-mono font-medium text-[11px] text-[var(--color-ink-2)]">{label}</span>
    </div>
  );
}
