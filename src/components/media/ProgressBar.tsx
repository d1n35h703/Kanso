import React from "react";

interface ProgressBarProps {
  current: number;
  total?: number | null;
  unit?: string;
  showText?: boolean;
  className?: string;
}

export const ProgressBar: React.FC<ProgressBarProps> = ({
  current,
  total,
  unit = "",
  showText = true,
  className = "",
}) => {
  const hasTotal = total != null && total > 0;
  const percentage = hasTotal ? Math.min(100, Math.max(0, (current / total) * 100)) : 0;
  const isComplete = hasTotal && percentage >= 100;

  return (
    <div className={`space-y-1.5 w-full ${className}`}>
      {showText && (
        <div className="flex items-center justify-between text-[11px] font-mono text-[var(--color-muted)] tabular-nums">
          <span>
            {current}
            {hasTotal ? ` / ${total}` : ""}{unit ? ` ${unit}` : ""}
          </span>
          {hasTotal ? (
            <span className={isComplete ? "text-[var(--color-ok)] font-semibold" : ""}>
              {Math.round(percentage)}%
            </span>
          ) : (
            <span>{total === 0 ? "0%" : "Ongoing"}</span>
          )}
        </div>
      )}
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={hasTotal ? total : undefined}
        aria-valuenow={current}
        className="h-1.5 w-full bg-[var(--color-paper-2)] rounded-full overflow-hidden"
      >
        <div
          className={`h-full rounded-full transition-all duration-300 ${
            isComplete ? "bg-[var(--color-ok)]" : "bg-[var(--color-accent)]"
          }`}
          style={{ width: `${hasTotal ? percentage : total === 0 ? 0 : Math.min(100, current > 0 ? 50 : 0)}%` }}
        />
      </div>
    </div>
  );
};
