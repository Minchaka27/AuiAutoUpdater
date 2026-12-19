import { useEffect, useRef } from 'react';
import { FileArchive, Globe, Infinity as InfinityIcon, X } from 'lucide-react';
import type { DetectedDownload, Flavor } from '../types';
import { formatBytes, formatDateTime } from '../lib/format';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useI18n } from '../i18n';
import { Button } from './Button';

interface DownloadPromptProps {
  download: DetectedDownload | null;
  busy: boolean;
  onChoose: (flavor: Flavor) => void;
  onDismiss: () => void;
}

/** Suggests a detected ZIP without ever starting an installation automatically. */
export function DownloadPrompt({ download, busy, onChoose, onDismiss }: DownloadPromptProps) {
  const { t, locale } = useI18n();
  const dialogRef = useRef<HTMLDivElement>(null);
  // Keep Tab / Shift+Tab inside the dialog while a download is proposed.
  useFocusTrap(dialogRef, download !== null);

  useEffect(() => {
    if (!download) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !busy) onDismiss();
    };
    document.addEventListener('keydown', onKey);
    dialogRef.current?.focus();
    return () => document.removeEventListener('keydown', onKey);
  }, [download, busy, onDismiss]);

  if (!download) return null;

  return (
    <div
      className="modal-overlay"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onDismiss();
      }}
    >
      <div
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-label={t('download.title')}
        ref={dialogRef}
        tabIndex={-1}
      >
        <div className="modal-header">
          <h2 className="modal-title">{t('download.title')}</h2>
          <button
            type="button"
            className="modal-close"
            onClick={onDismiss}
            disabled={busy}
            aria-label={t('common.close')}
          >
            <X size={18} />
          </button>
        </div>
        <div className="modal-body">
          <div className="callout callout-info">
            <FileArchive size={22} />
            <div>
              <strong>{download.fileName}</strong>
              <p className="muted">{t('download.stableHint')}</p>
            </div>
          </div>
          <dl className="detail-list">
            <dt>{t('common.size')}</dt>
            <dd>{formatBytes(download.sizeBytes, locale)}</dd>
            <dt>{t('download.detectedAt')}</dt>
            <dd>{formatDateTime(download.detectedAt, locale)}</dd>
            <dt>{t('common.path')}</dt>
            <dd className="mono truncate" title={download.path}>
              {download.path}
            </dd>
          </dl>
          <p className="muted">
            <strong>{t('download.noInstallStrong')}</strong> {t('download.noInstallBody')}
          </p>
          <div className="card-actions">
            <Button
              variant="primary"
              icon={<Globe size={16} />}
              disabled={busy}
              onClick={() => onChoose('retail')}
            >
              {t('download.useForRetail')}
            </Button>
            <Button
              variant="secondary"
              icon={<InfinityIcon size={16} />}
              disabled={busy}
              onClick={() => onChoose('forever')}
            >
              {t('download.useForForever')}
            </Button>
          </div>
        </div>
        <div className="modal-actions">
          <Button variant="ghost" onClick={onDismiss} disabled={busy}>
            {t('download.dismiss')}
          </Button>
        </div>
      </div>
    </div>
  );
}
