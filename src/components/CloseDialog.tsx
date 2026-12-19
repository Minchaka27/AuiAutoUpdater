import { useEffect, useRef } from 'react';
import { Minus, X } from 'lucide-react';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useI18n } from '../i18n';
import { Button } from './Button';

interface CloseDialogProps {
  open: boolean;
  onMinimizeToTray: () => void;
  onQuit: () => void;
  onCancel: () => void;
}

/**
 * Shown when the window close button (or Alt+F4) is pressed: lets the user
 * hide the window to the notification area (the process keeps running,
 * downloads monitoring and update checks continue) or quit the application
 * completely. Dismissing the dialog (X, Escape, overlay click) keeps the
 * window open.
 */
export function CloseDialog({ open, onMinimizeToTray, onQuit, onCancel }: CloseDialogProps) {
  const { t } = useI18n();
  const dialogRef = useRef<HTMLDivElement>(null);
  // Keep Tab / Shift+Tab inside the dialog while it is open.
  useFocusTrap(dialogRef, open);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onCancel();
    };
    document.addEventListener('keydown', onKey);
    dialogRef.current?.focus();
    return () => document.removeEventListener('keydown', onKey);
  }, [open, onCancel]);

  if (!open) return null;

  return (
    <div
      className="modal-overlay"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onCancel();
      }}
    >
      <div
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-label={t('app.closeDialogTitle')}
        ref={dialogRef}
        tabIndex={-1}
      >
        <div className="modal-header">
          <h2 className="modal-title">{t('app.closeDialogTitle')}</h2>
          <button
            type="button"
            className="modal-close"
            onClick={onCancel}
            aria-label={t('common.close')}
          >
            <X size={18} />
          </button>
        </div>
        <div className="modal-body">
          <p>{t('app.closeDialogBody')}</p>
        </div>
        <div className="modal-actions">
          <Button variant="danger" onClick={onQuit}>
            {t('app.closeDialogQuit')}
          </Button>
          <Button variant="primary" icon={<Minus size={16} />} onClick={onMinimizeToTray}>
            {t('app.closeDialogMinimize')}
          </Button>
        </div>
      </div>
    </div>
  );
}
