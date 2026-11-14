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
      "inline-flex items-center justify-center font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#d98b48] focus-visible:ring-offset-2 focus-visible:ring-offset-[#101214] disabled:pointer-events-none disabled:opacity-50 select-none cursor-pointer rounded-lg";

    const variantStyles = {
      default: "bg-[#252a2e] text-[#f3f0ea] hover:bg-[#32393e] border border-[#2d3338]",
      accent: "bg-[#d98b48] text-[#101214] hover:bg-[#f0b77d] font-semibold shadow-sm",
      outline: "border border-[#2d3338] bg-transparent text-[#f3f0ea] hover:bg-[#191d20] hover:border-[#3d454c]",
      ghost: "text-[#a3a6a8] hover:text-[#f3f0ea] hover:bg-[#252a2e]/60",
      destructive: "bg-red-950/70 border border-red-800 text-red-200 hover:bg-red-900/80",
    };

    const sizeStyles = {
      sm: "h-8 px-3 text-xs gap-1.5",
      md: "h-9 px-4 text-xs gap-2",
      lg: "h-11 px-6 text-sm gap-2.5",
      icon: "h-9 w-9 p-0",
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
