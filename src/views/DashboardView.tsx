import { useCallback, useEffect, useMemo, useRef, useState, type ComponentType } from 'react';
import {
  CircleHelp,
  Copy,
  ExternalLink,
  Globe,
  Infinity as InfinityIcon,
  RefreshCw,
  Settings as SettingsIcon,
} from 'lucide-react';
import type { Flavor, GameStatus, Settings, UpdateCheckResult, ViewId } from '../types';
import { FLAVOR_LABELS, OFFICIAL_CHANGELOG_URL } from '../types';
import {
  checkForUpdates,
  detectInstallations,
  getLastUpdateCheck,
  isWowRunning,
  openDownloadPage,
} from '../lib/tauri';
import { errorMessage, formatDateTime, truncateMiddle } from '../lib/format';
import { findAvailableUpdates } from '../lib/versions';
import { useI18n } from '../i18n';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import {
  Badge,
  Card,
  CommandKeycap,
  ErrorBanner,
  PageHeader,
  SkeletonLines,
} from '../components/ui';
import { useToast } from '../components/Toast';

type IconComponent = ComponentType<{ size?: number | string; className?: string }>;

const FLAVOR_ICONS: Record<Flavor, IconComponent> = {
  retail: Globe,
  forever: InfinityIcon,
};

interface DashboardViewProps {
  settings: Settings | null;
  settingsLoading: boolean;
  onNavigate: (view: ViewId) => void;
}

/**
 * Last known statuses, kept across view remounts so the cards never flash a
 * skeleton while a refresh is in flight (navigation back to the dashboard,
 * settings change...).
 */
let cachedStatuses: GameStatus[] | null = null;

/**
 * Last update check result, kept across view remounts and keyed by source
 * URL so a result fetched for one manifest is never shown for another.
 * The backend also persists it (see `last_update_check`), which covers
 * application restarts.
 */
let cachedUpdateCheck: { sourceUrl: string; result: UpdateCheckResult } | null = null;

function StatusBadge({ status, loading }: { status: GameStatus | undefined; loading: boolean }) {
  const { t } = useI18n();
  let label = t('common.unknown');
  let tone = 'neutral';

  if (loading && !status) label = t('dashboard.statusAnalyzing');
  else if (!status) label = t('common.unknown');
  else if (!status.path) label = t('common.notConfigured');
  else if (!status.exists) {
    label = t('dashboard.statusFolderNotFound');
    tone = 'danger';
  } else if (!status.valid) {
    label = t('dashboard.statusInvalidInstall');
    tone = 'warning';
  } else {
    label = t('dashboard.statusOperational');
    tone = 'success';
  }

  return (
    <span className={`status-indicator status-${tone}`}>
      <span className="status-dot" aria-hidden="true" />
      {label}
    </span>
  );
}

export function DashboardView({ settings, settingsLoading, onNavigate }: DashboardViewProps) {
  const toast = useToast();
  const { t, locale } = useI18n();
  const [statuses, setStatuses] = useState<GameStatus[] | null>(cachedStatuses);
  const [statusesLoading, setStatusesLoading] = useState(cachedStatuses === null);
  const [statusesError, setStatusesError] = useState<string | null>(null);
  const [wowRunning, setWowRunning] = useState<boolean | null>(null);
  const sourceUrl = settings?.manifestUrl?.trim() ?? '';
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(
    cachedUpdateCheck?.sourceUrl === sourceUrl ? cachedUpdateCheck.result : null,
  );
  const [updateLoading, setUpdateLoading] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [helpOpen, setHelpOpen] = useState(false);
  const helpButtonRef = useRef<HTMLButtonElement>(null);
  // Return focus to the "?" trigger when the help modal closes.
  const closeHelp = useCallback(() => {
    setHelpOpen(false);
    helpButtonRef.current?.focus();
  }, []);

  const refreshStatuses = useCallback(async () => {
    setStatusesLoading(true);
    setStatusesError(null);
    try {
      const fresh = await detectInstallations();
      cachedStatuses = fresh;
      setStatuses(fresh);
    } catch (err) {
      setStatusesError(errorMessage(err));
    } finally {
      setStatusesLoading(false);
    }
  }, []);

  const refreshWow = useCallback(async () => {
    try {
      setWowRunning(await isWowRunning());
    } catch {
      setWowRunning(null);
    }
  }, []);

  useEffect(() => {
    void refreshStatuses();
    void refreshWow();
  }, [refreshStatuses, refreshWow, settings]);

  /**
   * Loads the cached result of the last successful check so the releases
   * stay displayed without requiring a manual click (and without
   * downloading the source again). The backend only returns a cache that
   * matches the currently configured source URL.
   */
  useEffect(() => {
    if (!sourceUrl) {
      cachedUpdateCheck = null;
      setUpdateResult(null);
      return;
    }
    let cancelled = false;
    getLastUpdateCheck()
      .then((result) => {
        if (cancelled) return;
        if (result) {
          cachedUpdateCheck = { sourceUrl, result };
          setUpdateResult(result);
          setUpdateError(null);
        } else if (cachedUpdateCheck && cachedUpdateCheck.sourceUrl !== sourceUrl) {
          // The source changed: a result cached for the old one must go.
          cachedUpdateCheck = null;
          setUpdateResult(null);
        }
      })
      .catch(() => {
        // No cached result readable: the manual check button remains.
      });
    return () => {
      cancelled = true;
    };
  }, [sourceUrl]);

  const byFlavor = useMemo(() => {
    const map = new Map<Flavor, GameStatus>();
    for (const status of statuses ?? []) map.set(status.flavor, status);
    return map;
  }, [statuses]);

  /**
   * Releases strictly newer than the installed version of their flavor
   * (mirrors the backend notification logic). Drives the assisted download
   * block merged into the Updates card: active when an update exists,
   * grayed out otherwise.
   */
  const availableUpdates = useMemo(
    () =>
      findAvailableUpdates(
        updateResult?.releases ?? [],
        (flavor) => byFlavor.get(flavor)?.installedVersion,
      ),
    [updateResult, byFlavor],
  );
  const hasAvailableUpdate = availableUpdates.size > 0;
  const availableUpdatesSummary = Array.from(availableUpdates.entries())
    .map(([flavor, release]) => `${FLAVOR_LABELS[flavor]} ${release.version}`)
    .join(' · ');

  const runUpdateCheck = async () => {
    if (!sourceUrl) return;
    setUpdateLoading(true);
    setUpdateError(null);
    try {
      const result = await checkForUpdates(sourceUrl);
      cachedUpdateCheck = { sourceUrl, result };
      setUpdateResult(result);
    } catch (err) {
      cachedUpdateCheck = null;
      setUpdateResult(null);
      setUpdateError(errorMessage(err));
    } finally {
      setUpdateLoading(false);
    }
  };

  const openPerks = async () => {
    try {
      await openDownloadPage();
      toast.push('info', t('dashboard.perksOpenedToast'));
    } catch (err) {
      toast.push('error', errorMessage(err));
    }
  };

  const copyText = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast.push('success', t('dashboard.copiedToast'));
    } catch {
      toast.push('error', t('dashboard.copyFailedToast'));
    }
  };

  return (
    <div className="stack dashboard-stack">
      <PageHeader
        title={t('dashboard.title')}
        subtitle={t('dashboard.subtitle')}
        actions={
          <>
            {wowRunning === true ? (
              <span
                className="status-indicator status-warning"
                title={t('dashboard.wowRunningHint')}
              >
                <span className="status-dot" aria-hidden="true" />
                {t('dashboard.wowRunning')}
              </span>
            ) : wowRunning === false ? (
              <span className="status-indicator status-success">
                <span className="status-dot" aria-hidden="true" />
                {t('dashboard.wowClosed')}
              </span>
            ) : (
              <span className="status-indicator status-neutral">
                <span className="status-dot" aria-hidden="true" />
                {t('dashboard.wowUnknown')}
              </span>
            )}
            <Button
              variant="ghost"
              size="sm"
              icon={<RefreshCw size={16} />}
              loading={statusesLoading}
              onClick={() => {
                void refreshStatuses();
                void refreshWow();
              }}
            >
              {t('common.refresh')}
            </Button>
          </>
        }
      />

      {statusesError && (
        <ErrorBanner
          title={t('dashboard.detectError')}
          message={statusesError}
          onRetry={() => void refreshStatuses()}
        />
      )}

      <div className="card-grid">
        {(['retail', 'forever'] as Flavor[]).map((flavor) => {
          const Icon = FLAVOR_ICONS[flavor];
          const status = byFlavor.get(flavor);
          const configuredPath = flavor === 'retail' ? settings?.retailPath : settings?.foreverPath;
          const path = status?.path || configuredPath || '';
          return (
            <Card key={flavor} className="flavor-card">
              <div className="flavor-card-header">
                <div className="flavor-icon">
                  <Icon size={20} />
                </div>
                <div className="flavor-title">
                  <h2>{FLAVOR_LABELS[flavor]}</h2>
                  <span className="flavor-sub mono">
                    {flavor === 'retail' ? t('dashboard.packRetail') : t('dashboard.packForever')}
                  </span>
                </div>
                <StatusBadge status={status} loading={statusesLoading} />
              </div>
              {statusesLoading && !status ? (
                <SkeletonLines count={3} />
              ) : (
                <div className="flavor-summary">
                  <div className="flavor-version-block">
                    <span className="flavor-version mono">{status?.installedVersion ?? '—'}</span>
                    <span className="flavor-version-label">{t('dashboard.installedVersion')}</span>
                  </div>
                  <dl className="detail-list flavor-detail-list">
                    <dt>{t('common.path')}</dt>
                    <dd className="mono truncate" title={path || undefined}>
                      {path || '—'}
                    </dd>
                    <dt>{t('dashboard.state')}</dt>
                    <dd className="muted">
                      {status?.message ??
                        (settingsLoading
                          ? t('dashboard.loadingSettings')
                          : t('dashboard.noDetectionData'))}
                    </dd>
                  </dl>
                </div>
              )}
              <div className="flavor-route">
                <span className="mono">ZIP</span>
                <span className="route-arrow" aria-hidden="true">
                  →
                </span>
                <span className="flavor-route-target">
                  {t('game.interfaceFolder')} + {t('game.fonts')}
                </span>
                <span className="route-arrow" aria-hidden="true">
                  →
                </span>
                <CommandKeycap />
              </div>
              <div className="card-actions">
                <Button variant="secondary" size="sm" onClick={() => onNavigate(flavor)}>
                  {t('dashboard.manageInstall')}
                </Button>
              </div>
            </Card>
          );
        })}
      </div>

      <Card>
        <div className="card-header-row updates-card-header">
          <h2 className="card-title">{t('common.updates')}</h2>
          <div className="card-header-actions">
            {sourceUrl && (
              <Button
                variant="secondary"
                size="sm"
                icon={<RefreshCw size={15} />}
                loading={updateLoading}
                onClick={() => void runUpdateCheck()}
              >
                {t('dashboard.checkUpdates')}
              </Button>
            )}
            <Button
              variant={hasAvailableUpdate ? 'primary' : 'secondary'}
              size="sm"
              icon={<ExternalLink size={16} />}
              disabled={!hasAvailableUpdate}
              title={hasAvailableUpdate ? undefined : t('dashboard.noUpdateHint')}
              onClick={() => void openPerks()}
            >
              {t('common.openPerks')}
            </Button>
            <button
              type="button"
              ref={helpButtonRef}
              className="icon-btn"
              onClick={() => setHelpOpen(true)}
              aria-haspopup="dialog"
              aria-expanded={helpOpen}
              aria-label={t('dashboard.helpTitle')}
              title={t('dashboard.helpTitle')}
            >
              <CircleHelp size={18} />
            </button>
          </div>
        </div>
        {sourceUrl && !hasAvailableUpdate && (
          <p className="muted update-hint">{t('dashboard.noUpdateHint')}</p>
        )}
        {sourceUrl ? (
          <>
            <p className="muted">
              {sourceUrl === OFFICIAL_CHANGELOG_URL
                ? t('dashboard.officialChangelog')
                : t('dashboard.configuredManifest')}
              <span className="mono">{sourceUrl}</span>
            </p>
            {updateError && (
              <ErrorBanner
                title={t('dashboard.checkError')}
                message={updateError}
                onRetry={() => void runUpdateCheck()}
              />
            )}
            {updateResult && (
              <div className="update-result">
                <p className="muted">
                  {updateResult.message}{' '}
                  {t('dashboard.checkedOn', {
                    date: formatDateTime(updateResult.checkedAt, locale),
                  })}
                </p>
                {updateResult.releases.length === 0 ? (
                  <p className="muted">{t('dashboard.noReleases')}</p>
                ) : (
                  <ul className="release-list">
                    {updateResult.releases.map((release) => {
                      const url = release.url;
                      return (
                        <li key={`${release.flavor}-${release.version}`} className="release-item">
                          <div className="release-row">
                            <Badge variant={release.flavor === 'retail' ? 'info' : 'neutral'}>
                              {FLAVOR_LABELS[release.flavor]}
                            </Badge>
                            <span className="mono release-version">{release.version}</span>
                            {release.releasedAt && (
                              <span className="muted release-date">
                                {t('dashboard.publishedOn', {
                                  date: formatDateTime(release.releasedAt, locale),
                                })}
                              </span>
                            )}
                            {release.sha256 && (
                              <span className="muted mono release-sha" title={release.sha256}>
                                {t('dashboard.sha256', {
                                  hash: truncateMiddle(release.sha256, 16),
                                })}
                              </span>
                            )}
                            {url && (
                              <>
                                <span className="mono muted truncate release-url-text" title={url}>
                                  {url}
                                </span>
                                <button
                                  type="button"
                                  className="icon-btn"
                                  onClick={() => void copyText(url)}
                                  aria-label={t('dashboard.copyLink')}
                                  title={t('dashboard.copyLink')}
                                >
                                  <Copy size={14} />
                                </button>
                              </>
                            )}
                          </div>
                          {release.notes && (
                            <details className="release-details">
                              <summary>
                                {t('dashboard.viewChanges', {
                                  flavor: FLAVOR_LABELS[release.flavor],
                                })}
                              </summary>
                              <p className="release-notes">{release.notes}</p>
                            </details>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            )}
          </>
        ) : (
          <div className="empty-inline">
            <p className="muted">{t('dashboard.updatesDisabled')}</p>
            <Button
              size="sm"
              variant="secondary"
              icon={<SettingsIcon size={15} />}
              onClick={() => onNavigate('settings')}
            >
              {t('common.openSettings')}
            </Button>
          </div>
        )}
      </Card>

      <Modal
        open={helpOpen}
        title={t('dashboard.helpTitle')}
        onClose={closeHelp}
        actions={
          <Button variant="secondary" size="sm" onClick={closeHelp}>
            {t('common.close')}
          </Button>
        }
      >
        <section className="modal-section">
          <h3 className="modal-section-title">{t('dashboard.howItWorks')}</h3>
          <ol className="steps-list">
            <li>
              {t('dashboard.step1a')}
              <strong>atrocityUI</strong> {t('dashboard.step1b')} <strong>atrocity.gg/perks</strong>
              {t('dashboard.step1c')}
            </li>
            <li>
              {t('dashboard.step2a')} <strong>Retail</strong> {t('dashboard.step2b')}{' '}
              <strong>Forever</strong>
              {t('dashboard.step2c')}
            </li>
            <li>
              {t('dashboard.step3a')} <CommandKeycap /> {t('dashboard.step3b')}
            </li>
          </ol>
        </section>
        <section className="modal-section">
          <h3 className="modal-section-title">{t('dashboard.assistedDownload')}</h3>
          {hasAvailableUpdate && (
            <p className="muted">
              {t('dashboard.updateAvailableFor', { flavors: availableUpdatesSummary })}
            </p>
          )}
          <p className="muted">{t('dashboard.assistedDownloadBody')}</p>
          <p className="mono muted truncate" title={settings?.downloadsPath || undefined}>
            {settings?.downloadsPath
              ? t('dashboard.watchedFolder', { path: settings.downloadsPath })
              : t('dashboard.watchDisabled')}
          </p>
        </section>
      </Modal>
    </div>
  );
}
