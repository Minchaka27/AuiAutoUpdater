import type { ComponentType } from 'react';
import {
  DatabaseBackup,
  Gamepad2,
  Globe,
  Infinity as InfinityIcon,
  LayoutDashboard,
  ScrollText,
  Settings as SettingsIcon,
} from 'lucide-react';
import type { ViewId } from '../types';
import { version as appVersion } from '../../package.json';
import { cx } from '../lib/format';
import { useI18n } from '../i18n';

type IconComponent = ComponentType<{ size?: number | string; className?: string }>;

const NAV_ITEMS: { id: ViewId; labelKey: string; icon: IconComponent }[] = [
  { id: 'dashboard', labelKey: 'sidebar.dashboard', icon: LayoutDashboard },
  { id: 'retail', labelKey: 'sidebar.retail', icon: Globe },
  { id: 'forever', labelKey: 'sidebar.forever', icon: InfinityIcon },
  { id: 'backups', labelKey: 'sidebar.backups', icon: DatabaseBackup },
  { id: 'settings', labelKey: 'sidebar.settings', icon: SettingsIcon },
  { id: 'logs', labelKey: 'sidebar.logs', icon: ScrollText },
];

/** Side navigation (becomes a horizontal bar on small screens). */
export function Sidebar({ current, onNavigate }: { current: ViewId; onNavigate: (view: ViewId) => void }) {
  const { t } = useI18n();
  return (
    <aside className="sidebar">
      <div className="sidebar-brand">
        <span className="brand-logo">
          <Gamepad2 size={22} />
        </span>
        <span className="brand-text">
          <span className="brand-name">AuiUpdater</span>
          <span className="brand-sub">{t('sidebar.tagline')}</span>
        </span>
      </div>
      <nav className="sidebar-nav" aria-label={t('sidebar.navLabel')}>
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const label = t(item.labelKey);
          return (
            <button
              key={item.id}
              type="button"
              className={cx('nav-item', current === item.id && 'active')}
              onClick={() => onNavigate(item.id)}
              aria-current={current === item.id ? 'page' : undefined}
              title={label}
            >
              <Icon size={18} />
              <span className="nav-label">{label}</span>
            </button>
          );
        })}
      </nav>
      <div className="sidebar-footer">
        <span className="mono">v{appVersion}</span>
        <span>{t('sidebar.footer')}</span>
      </div>
    </aside>
  );
}
