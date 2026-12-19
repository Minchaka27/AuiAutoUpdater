import { Component, type ErrorInfo, type ReactNode } from 'react';
import { TriangleAlert } from 'lucide-react';
import { getActiveLocale, translate } from '../i18n';
import { Button } from './Button';

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  error: Error | null;
}

/**
 * Last-resort fallback: a render exception must never leave a blank window
 * with no explanation and no way out. The crash is logged to the console
 * (and thus to the persistent log file via the backend when possible) and
 * the user gets a clear message plus a reload button. Game folders and
 * backups are never touched by a render error.
 */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error('AuiUpdater interface crash:', error, info.componentStack);
  }

  render() {
    if (this.state.error === null) return this.props.children;

    const t = (key: string) => translate(getActiveLocale(), key);
    return (
      <div className="app-shell">
        <main className="app-content">
          <div className="card" role="alert">
            <h1 className="card-title">
              <TriangleAlert size={20} /> {t('errorBoundary.title')}
            </h1>
            <p className="muted">{t('errorBoundary.body')}</p>
            <p className="mono muted">{this.state.error.message}</p>
            <div className="card-actions">
              <Button variant="primary" onClick={() => window.location.reload()}>
                {t('errorBoundary.reload')}
              </Button>
            </div>
          </div>
        </main>
      </div>
    );
  }
}
