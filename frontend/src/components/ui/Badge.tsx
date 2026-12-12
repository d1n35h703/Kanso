import React from "react";
import { cn } from "../../lib/utils";

export interface BadgeProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: "default" | "accent" | "outline" | "subtle" | "success" | "warning";
}

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  const variantStyles = {
    default: "bg-[var(--color-paper-2)]/85 text-[var(--color-ink-2)] border-[var(--color-rule-subtle)]",
    accent: "bg-[var(--color-accent-soft)] text-[var(--color-accent)] border-[var(--color-accent)]/25",
    outline: "bg-[var(--color-surface)] text-[var(--color-ink-2)] border-[var(--color-rule-subtle)]",
    subtle: "bg-[var(--color-paper-2)]/70 text-[var(--color-muted)] border-transparent",
    success: "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-[var(--color-ok)]/25",
    warning: "bg-[var(--color-warn-soft)] text-[var(--color-warn)] border-[var(--color-warn)]/25",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium select-none",
        variantStyles[variant],
        className,
      )}
      {...props}
    />
  );
}
