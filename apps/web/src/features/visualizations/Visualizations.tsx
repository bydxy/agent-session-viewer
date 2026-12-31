import { useMemo } from 'react';
import { Button, Table } from '@asv/ui';
import type { CanonicalEvent } from '../../types';
import { useI18n } from '../../i18n';
import { deriveActivity, deriveFileChanges, deriveFlow, deriveSwimlanes, deriveWaterfall } from './analysis';
import './visualizations.css';

export interface VisualizationProps {
  events: CanonicalEvent[];
  onSelectEvent?: (eventId: string) => void;
}

const statusClass = (status: CanonicalEvent['status']): string => `asv-viz-status is-${status}`;

const statusGlyph = (status: CanonicalEvent['status']): string => {
  switch (status) {
    case 'success':
      return '✓';
    case 'error':
      return '✕';
    case 'retry':
      return '↻';
    case 'running':
      return '●';
    case 'neutral':
    default:
      return '·';
  }
};

const statusTextKey = (status: CanonicalEvent['status']): 'eventStatusSuccess' | 'eventStatusError' | 'eventStatusRetry' | 'eventStatusRunning' | 'eventStatusNeutral' => {
  switch (status) {
    case 'success':
      return 'eventStatusSuccess';
    case 'error':
      return 'eventStatusError';
    case 'retry':
      return 'eventStatusRetry';
    case 'running':
      return 'eventStatusRunning';
    case 'neutral':
    default:
      return 'eventStatusNeutral';
  }
};

function StatusBadge({ status }: { status: CanonicalEvent['status'] }): React.JSX.Element {
  const { t } = useI18n();
  const label = t(statusTextKey(status));
  return (
    <span className={`asv-viz-status-badge is-${status}`} aria-label={t('eventStatusAria', { status: label })}>
      <span aria-hidden="true">{statusGlyph(status)}</span>
      <span>{label}</span>
    </span>
  );
}

export function FlowGraphView({ events, onSelectEvent }: VisualizationProps): React.JSX.Element {
  const { t } = useI18n();
  const graph = useMemo(() => deriveFlow(events), [events]);
  const nodeById = useMemo(() => new Map(graph.nodes.map((node) => [node.id, node])), [graph.nodes]);
  const columns = Math.max(1, Math.min(4, Math.ceil(Math.sqrt(graph.nodes.length || 1))));
  return <section className="asv-viz-panel" aria-label={t('vizFlowAria')}>
    <header className="asv-viz-head"><div><h2>{t('vizFlowTitle')}</h2><p>{t('vizFlowDesc')}</p></div><span className="asv-viz-count">{t('vizFlowCount', { nodes: graph.nodes.length, links: graph.edges.length })}</span></header>
    {graph.nodes.length === 0 ? <p className="asv-viz-empty">{t('vizNoEvents')}</p> : <>
      <div className="asv-flow-grid" style={{ gridTemplateColumns: `repeat(${columns}, minmax(160px, 1fr))` }}>{graph.nodes.map((node) => <button type="button" key={node.id} className="asv-viz-flow-node" onClick={() => onSelectEvent?.(node.eventId)}><strong>#{node.ordinal} {node.kind}</strong><span>{node.label}</span><StatusBadge status={node.status} /></button>)}</div>
      {graph.edges.length > 0 ? <ol className="asv-flow-edges" aria-label={t('vizFlowEdgesAria')}>
        {graph.edges.map((edge) => {
          const fromNode = nodeById.get(edge.from);
          const toNode = nodeById.get(edge.to);
          if (!fromNode || !toNode) return null;
          return <li key={`${edge.from}-${edge.to}`}>
            <button
              type="button"
              className={`asv-flow-edge-chip${edge.inferred ? ' is-inferred' : ''}`}
              onClick={() => onSelectEvent?.(toNode.eventId)}
            >
              <span>#{fromNode.ordinal} {fromNode.kind}</span>
              <span aria-hidden="true">{edge.inferred ? '⇢' : '→'}</span>
              <span>#{toNode.ordinal} {toNode.kind}</span>
              {edge.inferred ? <small>{t('vizInferredSkip')}</small> : null}
            </button>
          </li>;
        })}
      </ol> : null}
    </>}
  </section>;
}

export function SwimlaneView({ events, onSelectEvent }: VisualizationProps): React.JSX.Element {
  const { t } = useI18n();
  const lanes = useMemo(() => [...deriveSwimlanes(events).entries()], [events]);
  return <section className="asv-viz-panel" aria-label={t('vizLanesAria')}><header className="asv-viz-head"><div><h2>{t('vizLanesTitle')}</h2><p>{t('vizLanesDesc')}</p></div><span className="asv-viz-count">{t('vizLanesCount', { count: lanes.length })}</span></header><div className="asv-swimlanes">{lanes.map(([actor, items]) => <div className="asv-swimlane" key={actor}><div className="asv-swimlane-label"><strong>{actor}</strong><small>{t('eventsUnit', { count: items.length })}</small></div><div className="asv-viz-swimlane-track">{items.map((item) => <button type="button" key={item.id} className="asv-swimlane-item" onClick={() => onSelectEvent?.(item.eventId)} title={item.label}><span>#{item.ordinal} {item.label}</span><StatusBadge status={item.status} /></button>)}</div></div>)}</div></section>;
}

export function WaterfallView({ events, onSelectEvent }: VisualizationProps): React.JSX.Element {
  const { t } = useI18n();
  const items = useMemo(() => deriveWaterfall(events), [events]);
  const withTime = items.filter((item) => item.start !== null);
  const min = withTime.length ? Math.min(...withTime.map((item) => item.start ?? 0)) : 0;
  const max = withTime.length ? Math.max(...withTime.map((item) => item.end ?? item.start ?? min)) : 0;
  const span = Math.max(1, max - min);
  return <section className="asv-viz-panel" aria-label={t('vizWaterfallAria')}><header className="asv-viz-head"><div><h2>{t('vizWaterfallTitle')}</h2><p>{t('vizWaterfallDesc')}</p></div><span className="asv-viz-count">{t('vizWaterfallCount', { count: items.length })}</span></header><div className="asv-waterfall">{items.map((item) => { const left = item.start === null ? 0 : ((item.start - min) / span) * 100; const width = item.start === null || item.end === null ? 2 : Math.max(2, ((item.end - item.start) / span) * 100); const durationLabel = item.status === 'running' ? t('vizRunning') : item.start !== null && item.end !== null ? `${Math.max(0, item.end - item.start)} ms` : t('vizOrdinalOnly'); return <button type="button" key={item.id} className="asv-waterfall-row" onClick={() => onSelectEvent?.(item.eventId)}><span className="asv-waterfall-label">#{item.ordinal} {item.label}</span><span className="asv-waterfall-track"><span className={`${statusClass(item.status)} asv-viz-waterfall-bar`} style={{ left: `${left}%`, width: `${width}%` }} /></span><StatusBadge status={item.status} /><span className="asv-waterfall-meta">{durationLabel}</span></button>; })}</div></section>;
}

export function FileChangesView({ events, onSelectEvent }: VisualizationProps): React.JSX.Element {
  const { t } = useI18n();
  const rows = useMemo(() => deriveFileChanges(events), [events]);
  return <section className="asv-viz-panel" aria-label={t('vizFilesAria')}><header className="asv-viz-head"><div><h2>{t('vizFilesTitle')}</h2><p>{t('vizFilesDesc')}</p></div><span className="asv-viz-count">{t('vizFilesCount', { count: rows.length })}</span></header><Table rows={rows} getKey={(row) => row.path} columns={[{ key: 'path', header: t('colFile'), render: (row) => <button type="button" className="asv-viz-link" onClick={() => onSelectEvent?.(events.find((event) => event.ordinal === row.lastOrdinal)?.id ?? '')}>{row.path}</button> }, { key: 'events', header: t('colEvents'), numeric: true }, { key: 'additions', header: '+', numeric: true }, { key: 'deletions', header: '-', numeric: true }]} /></section>;
}

export function ActivityView({ events, onSelectEvent }: VisualizationProps): React.JSX.Element {
  const { t } = useI18n();
  const points = useMemo(() => deriveActivity(events), [events]);
  const max = Math.max(1, ...points.map((point) => point.count));
  const totalEvents = points.reduce((total, point) => total + point.count, 0);
  return <section className="asv-viz-panel" aria-label={t('vizActivityAria')}><header className="asv-viz-head"><div><h2>{t('vizActivityTitle')}</h2><p>{t('vizActivityDesc')}</p></div><span className="asv-viz-count">{t('eventsUnit', { count: totalEvents })}</span></header><div className="asv-activity-grid">{points.map((point) => { const displayDate = point.date === 'unknown' ? t('statusUnknown') : point.date; const cellLabel = `${displayDate} · ${t('eventsUnit', { count: point.count })}`; return <button type="button" key={point.date} className="asv-activity-cell" title={cellLabel} aria-label={cellLabel} onClick={() => { if (point.firstEventId) onSelectEvent?.(point.firstEventId); }}><span className="asv-activity-bar" style={{ height: `${Math.max(8, (point.count / max) * 100)}%` }} /><small>{displayDate}</small><strong>{point.count}</strong>{point.errors ? <em>{t('vizActivityErrors', { count: point.errors })}</em> : null}</button>; })}</div><div className="asv-viz-foot"><Button size="sm" variant="ghost" disabled>{t('vizSourceFactsOnly')}</Button><span>{t('vizNoInventedTimestamps')}</span></div></section>;
}
