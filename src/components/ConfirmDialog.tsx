import { useEffect, type ReactNode } from "react";
import { Icon } from "./Icons";

interface ConfirmDialogProps {
  title: string;
  message: ReactNode;
  confirmLabel: string;
  busy?: boolean;
  /** Error from the last confirm attempt, shown inside the dialog. */
  error?: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ConfirmDialog({
  title,
  message,
  confirmLabel,
  busy = false,
  error = null,
  onCancel,
  onConfirm,
}: ConfirmDialogProps) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy) onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onCancel]);

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onCancel()}
    >
      <div className="modal modal-narrow" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title">
        <header className="modal-header">
          <h2 id="confirm-title">{title}</h2>
          <button type="button" className="icon-button" aria-label="Close" onClick={onCancel} disabled={busy}>
            <Icon id="i-close" size={11} />
          </button>
        </header>
        <div className="modal-body">
          <p className="confirm-message">{message}</p>
          {error && (
            <div className="alert" role="alert">
              {error}
            </div>
          )}
          <footer className="modal-footer">
            <button type="button" className="btn" onClick={onCancel} disabled={busy}>
              Cancel
            </button>
            <button type="button" className="btn danger" onClick={onConfirm} disabled={busy}>
              {busy ? "Working…" : confirmLabel}
            </button>
          </footer>
        </div>
      </div>
    </div>
  );
}
