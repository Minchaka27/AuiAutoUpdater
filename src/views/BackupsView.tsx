import { useCallback, useEffect, useState } from 'react';
import {
  DatabaseBackup,
  RefreshCw,
  RotateCcw,
  Settings as SettingsIcon,
  TriangleAlert,
} from 'lucide-react';
import type { BackupEntry, Settings, ViewId } from '../types';
import { FLAVOR_LABELS } from '../types';
import { listBackups, restoreBackup } from '../lib/tauri';
import { errorMessage, formatBytes, formatDateTime, truncateMiddle } from '../lib/format';
import { useI18n } from '../i18n';
import { Button } from '../components/Button';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { Badge, Card, EmptyState, ErrorBanner, PageHeader, SkeletonLines } from '../components/ui';
import { useToast } from '../components/Toast';

interface BackupsViewProps {
  settings: Settings | null;
  settingsLoading: boolean;
  onNavigate: (view: ViewId) => void;
}

export function BackupsView({ settings, settingsLoading, onNavigate }: BackupsViewProps) {
  const toast = useToast();
  const { t, locale } = useI18n();
  const backupRoot = settings?.backupRoot?.trim() ?? '';
  const [backups, setBackups] = useState<BackupEntry[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [target, setTarget] = useState<BackupEntry | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [restoreError, setRestoreError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!backupRoot) return;
    setLoading(true);
    setError(null);
    try {
      setBackups(await listBackups(backupRoot));
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [backupRoot]);

  useEffect(() => {
    setBackups(null);
    void refresh();
  }, [refresh]);

  // The backend enforces the origin folder to avoid restoring a
  // Retail/Forever backup into a different installation.
  const targetGameDir = (entry: BackupEntry): string => entry.gameDir;

  const doRestore = async () => {
    if (!target) return;
    setRestoring(true);
    setRestoreError(null);
    try {
      const result = await restoreBackup({
        backupId: target.id,
        backupRoot,
        gameDir: targetGameDir(target),
        flavor: target.flavor,
      });
      setTarget(null);
      toast.push('success', result.message || t('backups.restoreSuccessFallback'));
    } catch (err) {
      setTarget(null);
      setRestoreError(errorMessage(err));
    } finally {
      setRestoring(false);
    }
  };

  return (
    <div className="stack">
      <PageHeader
        title={t('backups.title')}
        subtitle={t('backups.subtitle')}
        actions={
          backupRoot ? (
            <Button
              variant="secondary"
              size="sm"
              icon={<RefreshCw size={15} />}
              loading={loading}
              onClick={() => void refresh()}
            >
              {t('common.refresh')}
            </Button>
          ) : undefined
        }
      />

      {!backupRoot ? (
        settingsLoading ? (
          <Card>
            <SkeletonLines count={3} />
          </Card>
        ) : (
          <Card>
            <EmptyState
              icon={<DatabaseBackup size={28} />}
              title={t('backups.noRootTitle')}
              action={
                <Button
                  variant="primary"
                  size="sm"
                  icon={<SettingsIcon size={15} />}
                  onClick={() => onNavigate('settings')}
                >
                  {t('common.openSettings')}
                </Button>
              }
            >
              <p className="muted">{t('backups.noRootBody')}</p>
            </EmptyState>
          </Card>
        )
      ) : (
        <Card>
          <div className="card-header-row">
            <h2 className="card-title">{t('backups.folderTitle')}</h2>
            <span className="mono muted truncate" title={backupRoot}>
              {backupRoot}
            </span>
          </div>
          <p className="muted">
            {t('backups.retention', { count: settings?.retainBackups ?? '?' })}
          </p>
          {restoreError && (
            <ErrorBanner
              title={t('backups.restoreError')}
              message={restoreError}
              onDismiss={() => setRestoreError(null)}
            />
          )}
          {error && (
            <ErrorBanner
              title={t('common.readError')}
              message={error}
              onRetry={() => void refresh()}
            />
          )}
          {loading && !backups ? (
            <SkeletonLines count={4} />
          ) : backups && backups.length === 0 ? (
            <EmptyState icon={<DatabaseBackup size={28} />} title={t('backups.emptyTitle')}>
              <p className="muted">{t('backups.emptyBody')}</p>
            </EmptyState>
          ) : backups ? (
            <div className="table-wrapper">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>{t('common.game')}</th>
                    <th>{t('backups.colId')}</th>
                    <th>{t('backups.colCreatedAt')}</th>
                    <th>{t('common.version')}</th>
                    <th className="cell-number">{t('common.size')}</th>
                    <th>{t('backups.colOriginFolder')}</th>
                    <th aria-label={t('common.actions')} />
                  </tr>
                </thead>
                <tbody>
                  {backups.map((backup) => (
                    <tr key={backup.id}>
                      <td>
                        <Badge variant={backup.flavor === 'retail' ? 'info' : 'neutral'}>
                          {FLAVOR_LABELS[backup.flavor]}
                        </Badge>
                      </td>
                      <td className="mono cell-nowrap" title={backup.id}>
                        {truncateMiddle(backup.id, 20)}
                      </td>
                      <td className="cell-nowrap">{formatDateTime(backup.createdAt, locale)}</td>
                      <td className="mono cell-nowrap">{backup.version ?? '—'}</td>
                      <td className="cell-number">{formatBytes(backup.sizeBytes, locale)}</td>
                      <td className="mono truncate cell-path" title={backup.gameDir}>
                        {backup.gameDir}
                      </td>
                      <td className="cell-actions">
                        <Button
                          size="sm"
                          variant="secondary"
                          icon={<RotateCcw size={14} />}
                          onClick={() => {
                            setRestoreError(null);
                            setTarget(backup);
                          }}
                        >
                          {t('backups.restore')}
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : null}
        </Card>
      )}

      <ConfirmDialog
        open={target !== null}
        title={t('backups.confirmTitle')}
        confirmLabel={t('backups.restore')}
        variant="danger"
        busy={restoring}
        onConfirm={() => void doRestore()}
        onCancel={() => {
          if (!restoring) setTarget(null);
        }}
      >
        {target && (
          <>
            <p>
              {t('backups.confirmBodyA')} <span className="mono">{target.id}</span>{' '}
              {t('backups.confirmBodyB', {
                flavor: FLAVOR_LABELS[target.flavor],
                date: formatDateTime(target.createdAt, locale),
              })}
            </p>
            <dl className="detail-list">
              <dt>{t('backups.targetFolder')}</dt>
              <dd className="mono truncate" title={targetGameDir(target)}>
                {targetGameDir(target)}
              </dd>
              <dt>{t('common.version')}</dt>
              <dd>{target.version ?? '—'}</dd>
            </dl>
            <div className="callout callout-warning">
              <TriangleAlert size={18} />
              <div>
                {t('backups.confirmWarningA')} <strong>Interface</strong>
                {t('backups.confirmWarningB')} <strong>Fonts</strong> {t('backups.confirmWarningC')}{' '}
                <strong>WTF</strong> {t('backups.confirmWarningD')}
              </div>
            </div>
          </>
        )}
      </ConfirmDialog>
    </div>
  );
}
