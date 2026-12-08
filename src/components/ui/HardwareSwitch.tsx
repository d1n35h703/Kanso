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
 * Teenage Engineering-inspired tactile slide switch (Uiverse hardware toggle pattern).
 * Uses a real accessible <input type="checkbox" className="sr-only" /> so screen readers,
 * keyboard navigation, and existing Testing Library `getByLabelText` / `checked` tests work natively.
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
          "relative w-11 h-6 rounded-[2px] border-[1.5px] border-[var(--color-rule)] transition-colors duration-75 flex items-center px-0.5 peer-focus-visible:outline-2 peer-focus-visible:outline-[var(--color-focus)] peer-focus-visible:outline-offset-2",
          checked ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)]" : "bg-[var(--color-paper-2)]",
        )}
      >
        {/* Recessed track status dot */}
        <span
          aria-hidden="true"
          className={cn(
            "w-1.5 h-1.5 rounded-full ml-1 transition-colors duration-75",
            checked ? "bg-[var(--color-accent)]" : "bg-[var(--color-muted)]/50",
          )}
        />
        {/* Machined keycap thumb */}
        <span
          aria-hidden="true"
          className={cn(
            "absolute top-0.5 left-0.5 w-4 h-4 rounded-[1px] border transition-transform duration-75",
            checked
              ? "translate-x-5 bg-[var(--color-accent)] border-[var(--color-ink)]"
              : "translate-x-0 bg-[var(--color-surface)] border-[var(--color-rule)]",
          )}
        />
      </span>
    </label>
  );
};
