import { useEffect, useId, useRef, type ReactNode } from 'react';
import { TriangleAlert, X } from 'lucide-react';
import { useI18n } from '../i18n';
import { useFocusTrap } from '../lib/useFocusTrap';
import { Button } from './Button';

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  children?: ReactNode;
  confirmLabel?: string;
  cancelLabel?: string;
  variant?: 'primary' | 'danger';
  busy?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Confirmation dialog (installation, restore…). */
export function ConfirmDialog(props: ConfirmDialogProps) {
  const { t } = useI18n();
  const {
    open,
    title,
    children,
    confirmLabel,
    cancelLabel,
    variant = 'primary',
    busy = false,
    onConfirm,
    onCancel,
  } = props;
  const dialogRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  // Keep Tab / Shift+Tab inside the dialog while it is open.
  useFocusTrap(dialogRef, open);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !busy) onCancel();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, busy, onCancel]);

  // Initial focus only when the dialog opens: a new onCancel identity (parent
  // re-render) must not steal the focus back to the container.
  useEffect(() => {
    if (!open) return;
    dialogRef.current?.focus();
  }, [open]);

  if (!open) return null;

  return (
    <div
      className="modal-overlay"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onCancel();
      }}
    >
      <div
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        ref={dialogRef}
        tabIndex={-1}
      >
        <div className="modal-header">
          <h2 className="modal-title" id={titleId}>
            {title}
          </h2>
          <button
            type="button"
            className="modal-close"
            onClick={onCancel}
            disabled={busy}
            aria-label={t('common.close')}
          >
            <X size={18} />
          </button>
        </div>
        <div className="modal-body">{children}</div>
        <div className="modal-actions">
          <Button variant="ghost" onClick={onCancel} disabled={busy}>
            {cancelLabel ?? t('common.cancel')}
          </Button>
          <Button
            variant={variant === 'danger' ? 'danger' : 'primary'}
            onClick={onConfirm}
            loading={busy}
            icon={variant === 'danger' ? <TriangleAlert size={16} /> : undefined}
          >
            {confirmLabel ?? t('common.confirm')}
          </Button>
        </div>
      </div>
    </div>
  );
}
