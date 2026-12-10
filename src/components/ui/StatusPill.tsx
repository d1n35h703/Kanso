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

  const pillSurface = {
    connected: "bg-[var(--color-ok-soft)] border-[var(--color-ok)]/20 text-[var(--color-ok)]",
    offline: "bg-[var(--color-paper-2)]/80 border-[var(--color-rule-subtle)] text-[var(--color-ink-2)]",
    syncing: "bg-[var(--color-accent-soft)] border-[var(--color-accent)]/25 text-[var(--color-accent)]",
    error: "bg-[var(--color-danger-soft)] border-[var(--color-danger)]/25 text-[var(--color-danger)]",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-2 px-3 py-1 rounded-full border text-xs select-none",
        pillSurface[status],
        className,
      )}
    >
      <span
        aria-hidden="true"
        className={cn("w-2 h-2 rounded-full inline-block shrink-0", indicatorColor[status])}
      />
      <span className="font-medium text-[11px]">{label}</span>
    </div>
  );
}
