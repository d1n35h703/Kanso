import React from "react";
import { cn } from "../../lib/utils";

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "default" | "accent" | "outline" | "ghost" | "destructive";
  size?: "sm" | "md" | "lg" | "icon";
  isLoading?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant = "default", size = "md", isLoading = false, children, disabled, ...props }, ref) => {
    const baseStyles =
      "inline-flex items-center justify-center font-medium rounded-xl border transition-all duration-150 focus-visible:outline-2 focus-visible:outline-[var(--color-focus)] focus-visible:outline-offset-2 disabled:pointer-events-none disabled:opacity-45 select-none cursor-pointer active:scale-[0.98]";

    const variantStyles = {
      default:
        "border-[var(--color-rule-subtle)] bg-[var(--color-surface-elevated)] text-[var(--color-ink)] shadow-[var(--shadow-spatial-card)] hover:bg-[var(--color-surface-hover)] hover:border-[var(--color-rule)]",
      accent:
        "border-transparent bg-[var(--color-accent)] text-[var(--color-accent-ink)] font-semibold shadow-[var(--shadow-spatial-accent)] hover:bg-[var(--color-accent-hover)]",
      outline:
        "border-[var(--color-rule-subtle)] bg-[var(--color-surface)] text-[var(--color-ink)] hover:bg-[var(--color-surface-elevated)] hover:border-[var(--color-rule)]",
      ghost:
        "border-transparent bg-transparent text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/70",
      destructive:
        "border-transparent bg-[var(--color-danger)] text-white font-semibold shadow-sm hover:opacity-90",
    };

    const sizeStyles = {
      sm: "h-8 px-3.5 text-xs gap-1.5",
      md: "h-9 px-4 text-xs gap-2",
      lg: "h-10 px-5 text-sm gap-2",
      icon: "h-8 w-8 p-0",
    };

    return (
      <button
        ref={ref}
        disabled={disabled || isLoading}
        className={cn(baseStyles, variantStyles[variant], sizeStyles[size], className)}
        {...props}
      >
        {isLoading && (
          <span className="w-3.5 h-3.5 border-2 border-current border-t-transparent rounded-full animate-spin mr-1" />
        )}
        {children}
      </button>
    );
  },
);

Button.displayName = "Button";
