import { useCallback, useEffect, useMemo, useState } from 'react';
import { RefreshCw, ScrollText, Search } from 'lucide-react';
import type { LogEntry } from '../types';
import { getLogFilePath, readLogs } from '../lib/tauri';
import { errorMessage, formatDateTime } from '../lib/format';
import { useI18n } from '../i18n';
import { Button } from '../components/Button';
import { Badge, Card, EmptyState, ErrorBanner, PageHeader, SkeletonLines } from '../components/ui';

function levelVariant(level: string): 'success' | 'warning' | 'danger' | 'info' | 'neutral' {
  switch (level.trim().toUpperCase()) {
    case 'ERROR':
    case 'ERR':
      return 'danger';
    case 'WARN':
    case 'WARNING':
      return 'warning';
    case 'INFO':
      return 'info';
    case 'DEBUG':
    case 'TRACE':
      return 'neutral';
    default:
      return 'neutral';
  }
}

export function LogsView() {
  const { t, locale } = useI18n();
  const [logs, setLogs] = useState<LogEntry[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState('');
  // Absolute path of the persistent log file, shown so the user can attach
  // it to a support request after a crash.
  const [logFilePath, setLogFilePath] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getLogFilePath()
      .then((path) => {
        if (!cancelled) setLogFilePath(path);
      })
      .catch(() => {
        // Path unavailable: the view works without it.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setLogs(await readLogs());
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const visible = useMemo(() => {
    const list = logs ?? [];
    const query = filter.trim().toLowerCase();
    if (!query) return list;
    return list.filter(
      (log) => log.message.toLowerCase().includes(query) || log.level.toLowerCase().includes(query),
    );
  }, [logs, filter]);

  return (
    <div className="stack">
      <PageHeader
        title={t('logs.title')}
        subtitle={t('logs.subtitle')}
        actions={
          <Button
            variant="secondary"
            size="sm"
            icon={<RefreshCw size={15} />}
            loading={loading}
            onClick={() => void refresh()}
          >
            {t('common.refresh')}
          </Button>
        }
      />
      <Card>
        {logFilePath && (
          <p className="muted mono truncate" title={logFilePath}>
            {t('logs.fileLocation', { path: logFilePath })}
          </p>
        )}
        <div className="input-row logs-filter">
          <Search size={16} className="muted-icon" />
          <input
            className="input"
            type="text"
            value={filter}
            placeholder={t('logs.filterPlaceholder')}
            onChange={(event) => setFilter(event.target.value)}
          />
        </div>
        {error && (
          <ErrorBanner
            title={t('common.readError')}
            message={error}
            onRetry={() => void refresh()}
          />
        )}
        {loading && !logs ? (
          <SkeletonLines count={6} />
        ) : visible.length === 0 ? (
          <EmptyState
            icon={<ScrollText size={28} />}
            title={logs && logs.length > 0 ? t('logs.emptyFilterTitle') : t('logs.emptyTitle')}
          >
            <p className="muted">
              {logs && logs.length > 0 ? t('logs.emptyFilterBody') : t('logs.emptyBody')}
            </p>
          </EmptyState>
        ) : (
          <ul className="log-list">
            {visible.map((log, index) => (
              <li key={index} className="log-entry">
                <span className="mono log-time" title={log.timestamp}>
                  {formatDateTime(log.timestamp, locale)}
                </span>
                <Badge variant={levelVariant(log.level)}>{log.level.toUpperCase()}</Badge>
                <span className="log-message">{log.message}</span>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
