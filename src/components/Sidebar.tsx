import { useEffect, useRef, useState, type ComponentType } from 'react';
import {
  DatabaseBackup,
  Globe,
  Infinity as InfinityIcon,
  LayoutDashboard,
  Menu,
  ScrollText,
  Settings as SettingsIcon,
  X,
} from 'lucide-react';
import type { ViewId } from '../types';
import { cx } from '../lib/format';
import { useI18n } from '../i18n';
import { AppUpdateFooter } from './AppUpdateFooter';

type IconComponent = ComponentType<{ size?: number | string; className?: string }>;
type NavItem = { id: ViewId; labelKey: string; icon: IconComponent };

const NAV_GROUPS: NavItem[][] = [
  [
    { id: 'dashboard', labelKey: 'sidebar.dashboard', icon: LayoutDashboard },
    { id: 'retail', labelKey: 'sidebar.retail', icon: Globe },
    { id: 'forever', labelKey: 'sidebar.forever', icon: InfinityIcon },
  ],
  [
    { id: 'backups', labelKey: 'sidebar.backups', icon: DatabaseBackup },
    { id: 'settings', labelKey: 'sidebar.settings', icon: SettingsIcon },
    { id: 'logs', labelKey: 'sidebar.logs', icon: ScrollText },
  ],
];

/** Side navigation (becomes an accessible disclosure menu on small screens). */
export function Sidebar({
  current,
  onNavigate,
}: {
  current: ViewId;
  onNavigate: (view: ViewId) => void;
}) {
  const { t } = useI18n();
  const [menuOpen, setMenuOpen] = useState(false);
  const menuButtonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setMenuOpen(false);
        menuButtonRef.current?.focus();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [menuOpen]);

  const navigate = (view: ViewId) => {
    setMenuOpen(false);
    onNavigate(view);
  };

  return (
    <aside className="sidebar">
      <div className="sidebar-brand">
        <img className="brand-logo" src="/favicon.svg" alt="" width={40} height={40} />
        <span className="brand-text">
          <span className="brand-name">AuiUpdater</span>
          <span className="brand-sub">{t('sidebar.tagline')}</span>
        </span>
      </div>
      <button
        type="button"
        ref={menuButtonRef}
        className="nav-menu-button"
        aria-label={t('sidebar.navLabel')}
        aria-expanded={menuOpen}
        aria-controls="main-navigation"
        onClick={() => setMenuOpen((open) => !open)}
      >
        {menuOpen ? <X size={16} /> : <Menu size={16} />}
      </button>
      <nav
        id="main-navigation"
        className={cx('sidebar-nav', menuOpen && 'open')}
        aria-label={t('sidebar.navLabel')}
      >
        {NAV_GROUPS.map((group, groupIndex) => (
          <div className="nav-group" key={groupIndex}>
            {group.map((item) => {
              const Icon = item.icon;
              const label = t(item.labelKey);
              return (
                <button
                  key={item.id}
                  type="button"
                  className={cx('nav-item', current === item.id && 'active')}
                  onClick={() => navigate(item.id)}
                  aria-current={current === item.id ? 'page' : undefined}
                  title={label}
                >
                  <Icon size={16} />
                  <span className="nav-label">{label}</span>
                </button>
              );
            })}
          </div>
        ))}
      </nav>
      <div className="sidebar-footer">
        <AppUpdateFooter />
      </div>
    </aside>
  );
}
