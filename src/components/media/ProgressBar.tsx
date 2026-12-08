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

  return (
    <div className={`space-y-1 w-full ${className}`}>
      {showText && (
        <div className="flex items-center justify-between text-[11px] font-mono text-[#a3a6a8]">
          <span>
            {current}
            {hasTotal ? ` / ${total}` : ""}{unit ? ` ${unit}` : ""}
          </span>
          {hasTotal ? <span>{Math.round(percentage)}%</span> : <span>{total === 0 ? "0%" : "Ongoing"}</span>}
        </div>
      )}
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={hasTotal ? total : undefined}
        aria-valuenow={current}
        className="h-1.5 w-full bg-[#101214] border border-[#252a2e] rounded-full overflow-hidden"
      >
        <div
          className="h-full bg-gradient-to-r from-[#d98b48] to-[#f0b77d] transition-all duration-300 rounded-full"
          style={{ width: `${hasTotal ? percentage : total === 0 ? 0 : Math.min(100, current > 0 ? 50 : 0)}%` }}
        />
      </div>
    </div>
  );
};
