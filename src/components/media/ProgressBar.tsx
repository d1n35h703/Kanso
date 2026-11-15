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
  const percentage =
    total && total > 0 ? Math.min(100, Math.max(0, (current / total) * 100)) : 0;

  return (
    <div className={`space-y-1 w-full ${className}`}>
      {showText && (
        <div className="flex items-center justify-between text-[11px] font-mono text-[#a3a6a8]">
          <span>
            {current}
            {total ? ` / ${total}` : ""}{unit ? ` ${unit}` : ""}
          </span>
          {total ? <span>{Math.round(percentage)}%</span> : <span>Ongoing</span>}
        </div>
      )}
      <div className="h-1.5 w-full bg-[#101214] border border-[#252a2e] rounded-full overflow-hidden">
        <div
          className="h-full bg-gradient-to-r from-[#d98b48] to-[#f0b77d] transition-all duration-300 rounded-full"
          style={{ width: `${total ? percentage : Math.min(100, current > 0 ? 50 : 0)}%` }}
        />
      </div>
    </div>
  );
};
