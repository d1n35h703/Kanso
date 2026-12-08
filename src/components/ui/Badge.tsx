import React from "react";
import { cn } from "../../lib/utils";

export interface BadgeProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: "default" | "accent" | "outline" | "subtle" | "success" | "warning";
}

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  const variantStyles = {
    default: "bg-[var(--color-paper)] text-[var(--color-ink)] border-[var(--color-rule-subtle)]",
    accent: "bg-[var(--color-accent-soft)] text-[var(--color-accent)] border-[var(--color-accent)]/40",
    outline: "bg-transparent text-[var(--color-ink-2)] border-[var(--color-rule-subtle)]",
    subtle: "bg-[var(--color-paper-2)] text-[var(--color-muted)] border-transparent",
    success: "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-[var(--color-ok)]/30",
    warning: "bg-[var(--color-warn-soft)] text-[var(--color-warn)] border-[var(--color-warn)]/30",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-1.5 rounded-[2px] border px-2 py-0.5 text-[11px] font-medium select-none",
        variantStyles[variant],
        className,
      )}
      {...props}
    />
  );
}
