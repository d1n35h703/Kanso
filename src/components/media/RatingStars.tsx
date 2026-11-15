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
      <div className="inline-flex items-center gap-1 bg-[#101214] border border-[#2d3338] px-2 py-0.5 rounded-full text-xs">
        <Star className={`${starSizes[size]} fill-[#d98b48] text-[#d98b48]`} />
        <span className="font-semibold text-[#f3f0ea] text-[11px] font-mono">
          {value}
          <span className="text-[#747a7d] font-normal">/{max}</span>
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
                isFilled ? "text-[#d98b48]" : "text-[#373e44] hover:text-[#747a7d]"
              }`}
            >
              <Star
                className={`${starSizes[size]} ${isFilled ? "fill-[#d98b48]" : ""}`}
              />
            </button>
          );
        })}
        {current > 0 && (
          <button
            type="button"
            onClick={() => onChange && onChange(null)}
            className="text-[10px] text-[#747a7d] hover:text-[#a3a6a8] ml-2 underline"
          >
            Clear
          </button>
        )}
      </div>
      <div className="text-[11px] text-[#a3a6a8] font-mono">
        {current > 0 ? `${current} / ${max} Score` : "Unrated"}
      </div>
    </div>
  );
};
