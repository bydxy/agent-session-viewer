import React, { lazy, Suspense, useState } from 'react';
import { Button } from '@asv/ui';
import type { Timeline3DCanvasProps } from '@asv/ui/timeline3d';
import type { CanonicalEvent } from '../../types';
import { useI18n } from '../../i18n';
import './view3d.css';

export interface Timeline3DViewProps {
  events: readonly CanonicalEvent[];
  selectedEventId?: string | null | undefined;
  onSelectEvent?: ((eventId: string) => void) | undefined;
  onFallbackTo2D?: (() => void) | undefined;
  className?: string;
}

interface ErrorBoundaryProps {
  children: React.ReactNode;
  onFallbackTo2D?: (() => void) | undefined;
  failedTitle: string;
  failedDesc: string;
  switchLabel: string;
}

interface ErrorBoundaryState {
  error: Error | null;
}

class Timeline3DErrorBoundary extends React.Component<ErrorBoundaryProps, ErrorBoundaryState> {
  public state: ErrorBoundaryState = { error: null };
  public static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }
  public render(): React.ReactNode {
    if (this.state.error) {
      return (
        <div className="asv-view3d-error" role="alert">
          <strong>{this.props.failedTitle}</strong>
          <span>{this.props.failedDesc}</span>
          <button type="button" onClick={this.props.onFallbackTo2D}>{this.props.switchLabel}</button>
        </div>
      );
    }
    return this.props.children;
  }
}

let timeline3DModulePromise: Promise<{ default: React.ComponentType<Timeline3DCanvasProps> }> | undefined;

const loadTimeline3D = (): Promise<{ default: React.ComponentType<Timeline3DCanvasProps> }> => {
  timeline3DModulePromise ??= import('@asv/ui/timeline3d').then((module) => ({
    default: module.Timeline3DCanvas,
  }));
  return timeline3DModulePromise;
};

const LazyTimeline3DCanvas = lazy(loadTimeline3D);

export const preloadTimeline3D = (): void => {
  void loadTimeline3D();
};

/** Dynamic-import 3D spatial view consuming canonical events read-only. */
export function Timeline3DView({
  events,
  selectedEventId,
  onSelectEvent,
  onFallbackTo2D,
  className,
}: Timeline3DViewProps): React.JSX.Element {
  const { t } = useI18n();
  const [showLabels, setShowLabels] = useState(true);
  const [resetKey, setResetKey] = useState(0);

  return (
    <section className={`asv-view3d${className ? ` ${className}` : ''}`} aria-label="3D spatial timeline view">
      <div className="asv-view3d-toolbar">
        <span className="asv-view3d-title">{t('view3dTitle', { count: events.length })}</span>
        <div className="asv-view3d-actions">
          <Button size="sm" variant="ghost" onClick={() => setResetKey((value) => value + 1)}>{t('resetCamera')}</Button>
          <Button size="sm" variant="ghost" onClick={() => setShowLabels((value) => !value)}>
            {showLabels ? t('hideLabels') : t('showLabels')}
          </Button>
          <Button size="sm" variant="secondary" onClick={onFallbackTo2D}>
            {t('backTo2D')}
          </Button>
        </div>
      </div>
      <Timeline3DErrorBoundary
        onFallbackTo2D={onFallbackTo2D}
        failedTitle={t('failed3DTitle')}
        failedDesc={t('failed3DDesc')}
        switchLabel={t('switchBack2D')}
      >
        <Suspense fallback={<div className="asv-view3d-loading" role="status">{t('loading3D')}</div>}>
          <LazyTimeline3DCanvas
            events={events}
            selectedEventId={selectedEventId}
            showLabels={showLabels}
            resetKey={resetKey}
            onSelectEvent={onSelectEvent}
            onFallbackTo2D={onFallbackTo2D}
          />
        </Suspense>
      </Timeline3DErrorBoundary>
    </section>
  );
}
