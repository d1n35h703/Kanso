import React from "react";
import { cn } from "../../lib/utils";

interface HardwareSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel: string;
  className?: string;
}

/**
 * Spatial pill toggle switch backed by an accessible <input type="checkbox" className="sr-only" />
 * so screen readers, keyboard navigation, and Testing Library queries work natively.
 */
export const HardwareSwitch: React.FC<HardwareSwitchProps> = ({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
  className,
}) => {
  return (
    <label
      className={cn(
        "relative inline-flex items-center cursor-pointer select-none",
        disabled && "opacity-45 cursor-not-allowed",
        className,
      )}
    >
      <input
        type="checkbox"
        aria-label={ariaLabel}
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
        className="sr-only peer"
      />
      <span
        className={cn(
          "relative w-11 h-6 rounded-full border transition-colors duration-200 flex items-center px-0.5 peer-focus-visible:outline-2 peer-focus-visible:outline-[var(--color-focus)] peer-focus-visible:outline-offset-2",
          checked
            ? "bg-[var(--color-accent)] border-transparent"
            : "bg-[var(--color-paper-3)] border-[var(--color-rule-subtle)]",
        )}
      >
        <span
          aria-hidden="true"
          className={cn(
            "w-5 h-5 rounded-full bg-white shadow-sm transition-transform duration-200",
            checked ? "translate-x-5" : "translate-x-0",
          )}
        />
      </span>
    </label>
  );
};
