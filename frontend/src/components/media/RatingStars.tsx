import React from "react";
import { Star } from "lucide-react";

interface RatingStarsProps {
  value: number | null | undefined;
  onChange?: (val: number | null) => void;
  max?: number;
  readOnly?: boolean;
  size?: "sm" | "md" | "lg";
}

export const RatingStars: React.FC<RatingStarsProps> = ({
  value,
  onChange,
  max = 10,
  readOnly = false,
  size = "md",
}) => {
  const current = value ?? 0;

  const starSizes = {
    sm: "w-3 h-3",
    md: "w-3.5 h-3.5",
    lg: "w-4 h-4",
  };

  if (readOnly) {
    if (!value) return null;
    return (
      <div className="inline-flex items-center gap-1 bg-[var(--color-paper-2)]/80 border border-[var(--color-rule-subtle)] px-2.5 py-0.5 rounded-full text-xs">
        <Star className={`${starSizes[size]} fill-[var(--color-accent)] text-[var(--color-accent)]`} />
        <span className="font-semibold text-[var(--color-ink)] text-[11px] font-mono tabular-nums">
          {value}
          <span className="text-[var(--color-muted)] font-normal">/{max}</span>
        </span>
      </div>
    );
  }

  return (
    <div className="space-y-1.5">
      <div className="flex items-center gap-1">
        {Array.from({ length: max }, (_, i) => i + 1).map((starNum) => {
          const isFilled = starNum <= current;
          return (
            <button
              key={starNum}
              type="button"
              disabled={readOnly}
              onClick={() => {
                if (onChange) {
                  onChange(starNum === current ? null : starNum);
                }
              }}
              title={`Rate ${starNum}/${max}`}
              className={`p-0.5 rounded transition-transform hover:scale-110 cursor-pointer ${
                isFilled ? "text-[var(--color-accent)]" : "text-[var(--color-rule-subtle)] hover:text-[var(--color-muted)]"
              }`}
            >
              <Star
                className={`${starSizes[size]} ${isFilled ? "fill-[var(--color-accent)]" : ""}`}
              />
            </button>
          );
        })}
        {current > 0 && (
          <button
            type="button"
            onClick={() => onChange && onChange(null)}
            className="text-[10px] text-[var(--color-muted)] hover:text-[var(--color-ink-2)] ml-2 underline"
          >
            Clear
          </button>
        )}
      </div>
      <div className="text-[11px] text-[var(--color-ink-2)] font-mono">
        {current > 0 ? `${current} / ${max} Score` : "Unrated"}
      </div>
    </div>
  );
};
