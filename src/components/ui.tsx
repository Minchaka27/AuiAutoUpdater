import type { ReactNode } from 'react';
import { LoaderCircle, TriangleAlert, X } from 'lucide-react';
import { cx } from '../lib/format';
import { useI18n } from '../i18n';
import { Button } from './Button';

/** Content card / section. */
export function Card({ children, className }: { children: ReactNode; className?: string }) {
  return <section className={cx('card', className)}>{children}</section>;
}

/** Page header with title, subtitle and right-aligned actions. */
export function PageHeader({
  title,
  subtitle,
  actions,
}: {
  title: string;
  subtitle?: string;
  actions?: ReactNode;
}) {
  return (
    <div className="page-header">
      <div>
        <h1 className="page-title">{title}</h1>
        {subtitle && <p className="page-subtitle">{subtitle}</p>}
      </div>
      {actions && <div className="page-actions">{actions}</div>}
    </div>
  );
}

type BadgeVariant = 'success' | 'warning' | 'danger' | 'info' | 'neutral';

export function Badge({
  variant = 'neutral',
  children,
  title,
}: {
  variant?: BadgeVariant;
  children: ReactNode;
  title?: string;
}) {
  return (
    <span className={cx('badge', `badge-${variant}`)} title={title}>
      {children}
    </span>
  );
}

export function Spinner({ size = 16 }: { size?: number }) {
  const { t } = useI18n();
  return <LoaderCircle className="spin" size={size} aria-label={t('common.loading')} />;
}

/** The in-game command that finalizes an atrocityUI installation. */
export function CommandKeycap() {
  return <kbd className="command-keycap">/aui</kbd>;
}

/** Persistent banner, with Retry / Dismiss actions. */
export function ErrorBanner({
  title,
  message,
  onRetry,
  onDismiss,
  variant = 'error',
}: {
  title?: string;
  message: string;
  onRetry?: () => void;
  onDismiss?: () => void;
  /** 'error' renders the red alert style; 'warning' the amber one. */
  variant?: 'error' | 'warning';
}) {
  const { t } = useI18n();
  return (
    <div
      className={cx('error-banner', variant === 'warning' && 'error-banner-warning')}
      role={variant === 'warning' ? 'status' : 'alert'}
    >
      <TriangleAlert size={18} className="error-banner-icon" />
      <div className="error-banner-content">
        <strong className="error-banner-title">{title ?? t('common.error')}</strong>
        <p className="error-banner-message">{message}</p>
        {onRetry && (
          <Button size="sm" variant="danger" onClick={onRetry}>
            {t('common.retry')}
          </Button>
        )}
      </div>
      {onDismiss && (
        <button
          type="button"
          className="error-banner-dismiss"
          onClick={onDismiss}
          aria-label={t('ui.dismissErrorLabel')}
        >
          <X size={16} />
        </button>
      )}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  children,
  action,
}: {
  icon?: ReactNode;
  title: string;
  children?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="empty-state">
      {icon && <div className="empty-icon">{icon}</div>}
      <h3 className="empty-title">{title}</h3>
      {children && <div className="empty-body">{children}</div>}
      {action && <div className="empty-action">{action}</div>}
    </div>
  );
}

/** Form field: label + control + hint or error. */
export function Field({
  label,
  hint,
  error,
  children,
}: {
  label: string;
  hint?: string;
  error?: string;
  children: ReactNode;
}) {
  return (
    <div className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && !error && <span className="field-hint">{hint}</span>}
      {error && <span className="field-error">{error}</span>}
    </div>
  );
}

/** Toggle switch with label and description. */
export function Toggle({
  label,
  description,
  checked,
  onChange,
  disabled = false,
}: {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <label className={cx('toggle', disabled && 'toggle-disabled')}>
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />

      <span className="toggle-track">
        <span className="toggle-thumb" />
      </span>
      <span className="toggle-text">
        <span className="toggle-label">{label}</span>
        {description && <span className="toggle-description">{description}</span>}
      </span>
    </label>
  );
}

/** Skeleton lines displayed during loading. */
export function SkeletonLines({ count = 3 }: { count?: number }) {
  return (
    <div className="skeleton-stack" aria-hidden="true">
      {Array.from({ length: count }, (_, index) => (
        <div
          key={index}
          className={cx('skeleton', 'skeleton-line', index === count - 1 && 'short')}
        />
      ))}
    </div>
  );
}
