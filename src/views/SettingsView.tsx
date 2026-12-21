import { useEffect, useMemo, useState } from 'react';
import { FolderOpen, Info, RotateCcw, Save } from 'lucide-react';
import type { Settings } from '../types';
import { DEFAULT_CHECK_INTERVAL_MINUTES, OFFICIAL_CHANGELOG_URL } from '../types';
import { isPreviewMode, pickFolder, saveSettings } from '../lib/tauri';
import { errorMessage } from '../lib/format';
import { isLocalHttpUrl } from '../lib/url';
import { getLocaleOverride, useI18n, type Locale, type TranslateFn } from '../i18n';
import { Button } from '../components/Button';
import {
  Badge,
  Card,
  ErrorBanner,
  Field,
  PageHeader,
  SkeletonLines,
  Toggle,
} from '../components/ui';
import { useToast } from '../components/Toast';

interface SettingsViewProps {
  settings: Settings | null;
  loading: boolean;
  error: string | null;
  onSaved: (settings: Settings) => void;
  onReload: () => Promise<void>;
}

interface SettingsForm {
  retailPath: string;
  foreverPath: string;
  backupRoot: string;
  downloadsPath: string;
  manifestUrl: string;
  checkIntervalMinutes: string;
  retainBackups: string;
  notificationsEnabled: boolean;
  launchOnStartup: boolean;
}

const EMPTY_FORM: SettingsForm = {
  retailPath: '',
  foreverPath: '',
  backupRoot: '',
  downloadsPath: '',
  manifestUrl: OFFICIAL_CHANGELOG_URL,
  checkIntervalMinutes: String(DEFAULT_CHECK_INTERVAL_MINUTES),
  retainBackups: '5',
  notificationsEnabled: true,
  launchOnStartup: false,
};

function toForm(settings: Settings | null): SettingsForm {
  if (!settings) return EMPTY_FORM;
  return {
    retailPath: settings.retailPath ?? '',
    foreverPath: settings.foreverPath ?? '',
    backupRoot: settings.backupRoot ?? '',
    downloadsPath: settings.downloadsPath ?? '',
    manifestUrl: settings.manifestUrl ?? '',
    checkIntervalMinutes: String(settings.checkIntervalMinutes),
    retainBackups: String(settings.retainBackups),
    notificationsEnabled: settings.notificationsEnabled,
    launchOnStartup: settings.launchOnStartup,
  };
}

function validate(form: SettingsForm, t: TranslateFn): Partial<Record<keyof SettingsForm, string>> {
  const errors: Partial<Record<keyof SettingsForm, string>> = {};
  const interval = Number(form.checkIntervalMinutes);
  if (!Number.isInteger(interval) || interval < 0 || interval > 10080) {
    errors.checkIntervalMinutes = t('settings.errorInterval');
  }
  const retain = Number(form.retainBackups);
  if (!Number.isInteger(retain) || retain < 1 || retain > 50) {
    errors.retainBackups = t('settings.errorRetain');
  }
  const url = form.manifestUrl.trim();
  if (url) {
    try {
      const parsed = new URL(url);
      const localHttp = isLocalHttpUrl(parsed);
      if (parsed.protocol !== 'https:' && !localHttp) {
        errors.manifestUrl = t('settings.errorManifestHttps');
      } else if (parsed.username || parsed.password) {
        errors.manifestUrl = t('settings.errorManifestCredentials');
      }
    } catch {
      errors.manifestUrl = t('settings.errorManifestInvalid');
    }
  }
  return errors;
}

function toSettings(form: SettingsForm): Settings {
  return {
    retailPath: form.retailPath.trim() || null,
    foreverPath: form.foreverPath.trim() || null,
    backupRoot: form.backupRoot.trim(),
    downloadsPath: form.downloadsPath.trim(),
    manifestUrl: form.manifestUrl.trim() || null,
    checkIntervalMinutes: Math.max(0, Math.floor(Number(form.checkIntervalMinutes) || 0)),
    notificationsEnabled: form.notificationsEnabled,
    launchOnStartup: form.launchOnStartup,
    retainBackups: Math.min(50, Math.max(1, Math.floor(Number(form.retainBackups) || 1))),
  };
}

export function SettingsView({ settings, loading, error, onSaved, onReload }: SettingsViewProps) {
  const toast = useToast();
  const { t, setLocale } = useI18n();
  const [localePref, setLocalePref] = useState<Locale | 'auto'>(
    () => getLocaleOverride() ?? 'auto',
  );
  const [form, setForm] = useState<SettingsForm>(() => toForm(settings));
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    setForm(toForm(settings));
  }, [settings]);

  const errors = useMemo(() => validate(form, t), [form, t]);
  const hasErrors = Object.keys(errors).length > 0;
  const dirty = useMemo(
    () => JSON.stringify(form) !== JSON.stringify(toForm(settings)),
    [form, settings],
  );

  const set = <K extends keyof SettingsForm>(key: K, value: SettingsForm[K]) => {
    setForm((current) => {
      const next = { ...current };
      next[key] = value;
      return next;
    });
  };

  const browse = async (
    key: 'retailPath' | 'foreverPath' | 'backupRoot' | 'downloadsPath',
    title: string,
  ) => {
    try {
      const selected = await pickFolder(title);
      if (selected) set(key, selected);
    } catch (err) {
      toast.push('error', errorMessage(err));
    }
  };

  const save = async () => {
    setSaving(true);
    setSaveError(null);
    try {
      const saved = await saveSettings(toSettings(form));
      onSaved(saved);
      toast.push(
        'success',
        isPreviewMode ? t('settings.saveSuccessPreview') : t('settings.saveSuccess'),
      );
    } catch (err) {
      setSaveError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const reset = () => {
    setForm(toForm(settings));
    setSaveError(null);
  };

  if (loading && !settings) {
    return (
      <div className="stack">
        <PageHeader title={t('settings.title')} subtitle={t('settings.subtitle')} />
        <Card>
          <SkeletonLines count={5} />
        </Card>
      </div>
    );
  }

  return (
    <div className="stack">
      <PageHeader
        title={t('settings.title')}
        subtitle={t('settings.subtitle')}
        actions={
          <>
            {dirty && <Badge variant="warning">{t('settings.unsavedChanges')}</Badge>}
            <Button
              variant="ghost"
              size="sm"
              icon={<RotateCcw size={15} />}
              disabled={!dirty || saving}
              onClick={reset}
            >
              {t('settings.reset')}
            </Button>
            <Button
              variant="primary"
              size="sm"
              icon={<Save size={15} />}
              loading={saving}
              disabled={hasErrors || !dirty}
              onClick={() => void save()}
            >
              {t('settings.save')}
            </Button>
          </>
        }
      />

      {error && !settings && (
        <ErrorBanner
          title={t('settings.loadError')}
          message={error}
          onRetry={() => void onReload()}
        />
      )}
      {saveError && (
        <ErrorBanner
          title={t('settings.saveError')}
          message={saveError}
          onDismiss={() => setSaveError(null)}
        />
      )}

      <div className="settings-grid">
        <Card className="settings-folders">
          <h2 className="card-title">{t('settings.folders')}</h2>
          <Field label={t('settings.retailFolderLabel')} hint={t('settings.retailFolderHint')}>
            <div className="input-row">
              <input
                className="input mono"
                type="text"
                value={form.retailPath}
                placeholder="C:\Program Files (x86)\World of Warcraft\_retail_"
                onChange={(event) => set('retailPath', event.target.value)}
              />

              <Button
                variant="secondary"
                icon={<FolderOpen size={16} />}
                onClick={() => void browse('retailPath', t('settings.browseRetailTitle'))}
              >
                {t('common.browse')}
              </Button>
            </div>
          </Field>
          <Field label={t('settings.foreverFolderLabel')} hint={t('settings.foreverFolderHint')}>
            <div className="input-row">
              <input
                className="input mono"
                type="text"
                value={form.foreverPath}
                placeholder="C:\Games\World of Warcraft Forever"
                onChange={(event) => set('foreverPath', event.target.value)}
              />

              <Button
                variant="secondary"
                icon={<FolderOpen size={16} />}
                onClick={() => void browse('foreverPath', t('settings.browseForeverTitle'))}
              >
                {t('common.browse')}
              </Button>
            </div>
          </Field>
          <Field label={t('settings.backupRootLabel')} hint={t('settings.backupRootHint')}>
            <div className="input-row">
              <input
                className="input mono"
                type="text"
                value={form.backupRoot}
                placeholder="C:\AuiUpdater\Backups"
                onChange={(event) => set('backupRoot', event.target.value)}
              />

              <Button
                variant="secondary"
                icon={<FolderOpen size={16} />}
                onClick={() => void browse('backupRoot', t('settings.browseBackupTitle'))}
              >
                {t('common.browse')}
              </Button>
            </div>
          </Field>
          <Field label={t('settings.downloadsLabel')} hint={t('settings.downloadsHint')}>
            <div className="input-row">
              <input
                className="input mono"
                type="text"
                value={form.downloadsPath}
                placeholder="C:\Users\you\Downloads"
                onChange={(event) => set('downloadsPath', event.target.value)}
              />

              <Button
                variant="secondary"
                icon={<FolderOpen size={16} />}
                onClick={() => void browse('downloadsPath', t('settings.browseDownloadsTitle'))}
              >
                {t('common.browse')}
              </Button>
            </div>
          </Field>
        </Card>

        <Card>
          <h2 className="card-title">{t('common.updates')}</h2>
          <Field
            label={t('settings.sourceLabel')}
            hint={t('settings.sourceHint')}
            error={errors.manifestUrl}
          >
            <input
              className="input mono"
              type="text"
              value={form.manifestUrl}
              placeholder={OFFICIAL_CHANGELOG_URL}
              onChange={(event) => set('manifestUrl', event.target.value)}
            />
          </Field>
          <Field
            label={t('settings.intervalLabel')}
            hint={t('settings.intervalHint')}
            error={errors.checkIntervalMinutes}
          >
            <input
              className="input"
              type="number"
              min={0}
              step={1}
              value={form.checkIntervalMinutes}
              onChange={(event) => set('checkIntervalMinutes', event.target.value)}
            />
          </Field>
        </Card>

        <Card>
          <h2 className="card-title">{t('settings.preferences')}</h2>
          <Field label={t('settings.languageLabel')} hint={t('settings.languageHint')}>
            <select
              className="input"
              value={localePref}
              onChange={(event) => {
                const value = event.target.value as Locale | 'auto';
                setLocalePref(value);
                setLocale(value);
              }}
            >
              <option value="auto">{t('settings.languageAuto')}</option>
              <option value="en">English</option>
              <option value="fr">Français</option>
            </select>
          </Field>
          <Toggle
            label={t('settings.notificationsLabel')}
            description={t('settings.notificationsDesc')}
            checked={form.notificationsEnabled}
            onChange={(value) => set('notificationsEnabled', value)}
          />
          <Toggle
            label={t('settings.launchOnStartupLabel')}
            description={t('settings.launchOnStartupDesc')}
            checked={form.launchOnStartup}
            onChange={(value) => set('launchOnStartup', value)}
          />
          <Field
            label={t('settings.retentionLabel')}
            hint={t('settings.retentionHint')}
            error={errors.retainBackups}
          >
            <input
              className="input"
              type="number"
              min={1}
              step={1}
              value={form.retainBackups}
              onChange={(event) => set('retainBackups', event.target.value)}
            />
          </Field>
        </Card>

        <Card className="settings-about">
          <h2 className="card-title">{t('settings.about')}</h2>
          <div className="callout callout-info">
            <Info size={16} />
            <div>
              <p>
                <strong>AuiUpdater</strong> {t('settings.aboutLine')}
              </p>
              <p className="muted">{t('settings.aboutPrivacy')}</p>
              {isPreviewMode && <p className="muted">{t('settings.previewNotice')}</p>}
            </div>
          </div>
        </Card>
      </div>
    </div>
  );
}
