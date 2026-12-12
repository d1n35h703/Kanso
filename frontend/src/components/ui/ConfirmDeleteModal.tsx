import React from "react";
import { Button } from "./Button";
import { useEscapeKey } from "../../hooks/useEscapeKey";

interface ConfirmDeleteModalProps {
  open: boolean;
  title?: string;
  description: React.ReactNode;
  confirmLabel?: string;
  isDeleting?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ConfirmDeleteModal({
  open,
  title = "Confirm Deletion",
  description,
  confirmLabel = "Delete",
  isDeleting = false,
  onCancel,
  onConfirm,
}: ConfirmDeleteModalProps) {
  useEscapeKey(open, onCancel);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/45 p-4 backdrop-blur-md"
      onClick={onCancel}
      role="alertdialog"
      aria-modal="true"
      aria-label={title}
    >
      <div
        className="w-full max-w-md rounded-2xl spatial-modal p-6"
        onClick={(e) => e.stopPropagation()}
      >
        <h3 className="text-sm font-semibold text-[var(--color-danger)]">{title}</h3>
        <div className="mt-2 text-xs text-[var(--color-ink-2)] leading-relaxed">{description}</div>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onCancel} disabled={isDeleting}>
            Cancel
          </Button>
          <Button variant="destructive" size="sm" onClick={onConfirm} disabled={isDeleting}>
            {isDeleting ? "Deleting..." : confirmLabel}
          </Button>
        </div>
      </div>
    </div>
  );
}
