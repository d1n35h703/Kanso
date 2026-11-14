import { cn } from "../../lib/utils";

export interface StatusPillProps {
  status: "connected" | "offline" | "syncing" | "error";
  label: string;
  className?: string;
}

export function StatusPill({ status, label, className }: StatusPillProps) {
  const dotColor = {
    connected: "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.5)]",
    offline: "bg-neutral-500",
    syncing: "bg-[#d98b48] animate-pulse shadow-[0_0_8px_rgba(217,139,72,0.5)]",
    error: "bg-red-500 shadow-[0_0_8px_rgba(239,68,68,0.5)]",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-2 px-2.5 py-1 rounded-full bg-[#191d20] border border-[#2d3338] text-xs text-[#a3a6a8] select-none",
        className,
      )}
    >
      <span className={cn("w-2 h-2 rounded-full inline-block transition-all", dotColor[status])} />
      <span className="font-medium text-[11px] text-[#f3f0ea]">{label}</span>
    </div>
  );
}
