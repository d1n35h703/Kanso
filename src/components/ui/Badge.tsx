import React from "react";
import { cn } from "../../lib/utils";

export interface BadgeProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: "default" | "accent" | "outline" | "subtle" | "success" | "warning";
}

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  const variantStyles = {
    default: "bg-[#252a2e] text-[#f3f0ea] border-[#2d3338]",
    accent: "bg-[#d98b48]/15 text-[#f0b77d] border-[#d98b48]/30",
    outline: "border-[#2d3338] text-[#a3a6a8]",
    subtle: "bg-[#191d20] text-[#747a7d] border-[#202428]",
    success: "bg-emerald-950/40 text-emerald-300 border-emerald-800/40",
    warning: "bg-amber-950/40 text-amber-300 border-amber-800/40",
  };

  return (
    <div
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-colors select-none",
        variantStyles[variant],
        className,
      )}
      {...props}
    />
  );
}
