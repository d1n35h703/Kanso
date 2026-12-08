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
      "inline-flex items-center justify-center font-medium rounded-[2px] border transition-transform duration-75 focus-visible:outline-2 focus-visible:outline-[var(--color-focus)] focus-visible:outline-offset-2 disabled:pointer-events-none disabled:opacity-45 select-none cursor-pointer";

    /* Subtle neobrutalist essence: only primary/keycap buttons carry a crisp 2px hard press shadow */
    const variantStyles = {
      default:
        "border-[var(--color-rule)] bg-[var(--color-surface)] text-[var(--color-ink)] shadow-[2px_2px_0_var(--color-shadow)] hover:bg-[var(--color-paper-2)] active:translate-x-[1.5px] active:translate-y-[1.5px] active:shadow-none",
      accent:
        "border-[var(--color-rule)] bg-[var(--color-accent)] text-[var(--color-accent-ink)] font-semibold shadow-[2px_2px_0_var(--color-shadow)] hover:bg-[var(--color-accent-hover)] active:translate-x-[1.5px] active:translate-y-[1.5px] active:shadow-none",
      outline:
        "border-[var(--color-rule-subtle)] bg-[var(--color-surface)] text-[var(--color-ink)] hover:border-[var(--color-ink)] hover:bg-[var(--color-paper)] active:translate-y-[1px]",
      ghost:
        "border-transparent bg-transparent text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]",
      destructive:
        "border-[var(--color-danger)] bg-[var(--color-danger)] text-[var(--color-accent-ink)] font-semibold shadow-[2px_2px_0_var(--color-shadow)] hover:opacity-90 active:translate-x-[1.5px] active:translate-y-[1.5px] active:shadow-none",
    };

    const sizeStyles = {
      sm: "h-8 px-3 text-xs gap-1.5",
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
