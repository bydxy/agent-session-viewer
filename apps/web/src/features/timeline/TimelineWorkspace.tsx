import { useEffect, useMemo, useRef, useState } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import { Button, CodeBlock, ContextMenu, DiffViewer, Tabs, Tooltip } from '@asv/ui';
import type { CanonicalEvent, JsonValue, SessionSummary } from '../../types';
import { useI18n, type UiLanguage } from '../../i18n';
import { sanitizeClipboardText, sanitizeJsonValue } from '../../services/redaction';
import './timeline.css';

export interface TimelineWorkspaceProps {
  summary?: SessionSummary;
  session?: SessionSummary;
  events: CanonicalEvent[];
  hasMore?: boolean;
  has_more?: boolean;
  offset?: number;
  selectedEventId?: string | null;
  onLoadOlder?: () => void;
  onLoadMore?: () => void;
  onLoadEventRaw?: (sessionId: string, eventId: string) => Promise<JsonValue>;
  onSelectEvent?: (event: CanonicalEvent) => void;
  onInspectEvent?: (event: CanonicalEvent) => void;
  className?: string;
}

const PREVIEW_LIMIT = 20_000;
const PREVIEW_LINES = 200;

const formatTime = (timestamp: string | null, unknownLabel: string, language: UiLanguage): string => {
  if (!timestamp) return unknownLabel;
  const value = new Date(timestamp);
  if (Number.isNaN(value.getTime())) return timestamp;
  return new Intl.DateTimeFormat(language === 'zh-CN' ? 'zh-CN' : 'en-US', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  }).format(value);
};

const metricValue = (value: number | null | undefined, unknownLabel: string): string => value === null || value === undefined ? unknownLabel : value.toLocaleString();

const getPreview = (text: string, expanded: boolean): { text: string; remaining: number } => {
  if (expanded) return { text, remaining: 0 };
  const lines = text.split('\n');
  const lineLimited = lines.length > PREVIEW_LINES ? lines.slice(0, PREVIEW_LINES).join('\n') : text;
  const preview = lineLimited.slice(0, PREVIEW_LIMIT);
  return { text: preview, remaining: Math.max(0, text.length - preview.length) };
};

function EventPreview({ event }: { event: CanonicalEvent }): React.JSX.Element {
  const { t } = useI18n();
  const [expanded, setExpanded] = useState(false);
  const preview = getPreview(event.summary, expanded);
  return <div className="asv-timeline-preview">
    <p className="asv-timeline-summary">{preview.text}</p>
    {preview.remaining > 0 ? <Button size="sm" variant="ghost" onClick={(click) => { click.stopPropagation(); setExpanded(true); }}>{t('expandRemainingChars', { count: preview.remaining.toLocaleString() })}</Button> : null}
  </div>;
}

function ExpandedEventDetail({
  event,
  onLoadEventRaw,
}: {
  event: CanonicalEvent;
  onLoadEventRaw?: (sessionId: string, eventId: string) => Promise<JsonValue>;
}): React.JSX.Element {
  const { t } = useI18n();
  const [tab, setTab] = useState('payload');
  const [lazyRaw, setLazyRaw] = useState<JsonValue | undefined>(undefined);
  const [loadingRaw, setLoadingRaw] = useState(false);
  const [rawError, setRawError] = useState<string | null>(null);
  const [retryToken, setRetryToken] = useState(0);

  useEffect(() => {
    setLazyRaw(undefined);
    setLoadingRaw(false);
    setRawError(null);
  }, [event.session_id, event.id]);

  useEffect(() => {
    if (tab !== 'raw' || lazyRaw !== undefined || event.raw !== null || !onLoadEventRaw) return;
    let active = true;
    setLoadingRaw(true);
    setRawError(null);
    void onLoadEventRaw(event.session_id, event.id)
      .then((value) => {
        if (active) setLazyRaw(value);
      })
      .catch((error: unknown) => {
        if (active) {
          setRawError(error instanceof Error ? error.message : t('unableToLoadRawJson'));
        }
      })
      .finally(() => {
        if (active) setLoadingRaw(false);
      });
    return () => {
      active = false;
    };
  }, [tab, lazyRaw, event.raw, event.session_id, event.id, onLoadEventRaw, retryToken, t]);

  const safePayload = useMemo(() => sanitizeJsonValue(event.data, ['data']), [event.data]);
  const payloadText = JSON.stringify(safePayload, null, 2);
  const lines = payloadText.split('\n').map((line, index) => ({ type: line.startsWith('+') ? 'add' as const : line.startsWith('-') ? 'del' as const : 'context' as const, text: line, oldLine: index + 1, newLine: index + 1 }));
  const hasDiff = event.tool_name === 'apply_patch' || payloadText.includes('*** Begin Patch') || payloadText.split('\n').some((line) => line.startsWith('diff --') || line.startsWith('@@'));
  const resolvedRaw = lazyRaw ?? event.raw;
  const rawText = tab === 'raw' ? (loadingRaw && resolvedRaw === null ? t('loadingRawJson') : JSON.stringify(sanitizeJsonValue(resolvedRaw, ['raw']), null, 2)) : payloadText;
  return <div className="asv-timeline-detail">
    <Tabs items={[{ id: 'payload', label: t('tabPayload') }, { id: 'raw', label: t('tabRawJson') }]} value={tab} onChange={setTab} />
    {tab === 'raw' && rawError ? (
      <div className="asv-timeline-raw-error">
        <p role="alert">{rawError}</p>
        <Button size="sm" variant="secondary" onClick={() => setRetryToken((current) => current + 1)}>{t('retry')}</Button>
      </div>
    ) : tab === 'payload' && hasDiff ? (
      <DiffViewer lines={lines} />
    ) : (
      <CodeBlock code={rawText} language={tab === 'raw' && loadingRaw && resolvedRaw === null ? 'text' : 'json'} />
    )}
  </div>;
}

export function TimelineWorkspace({ summary: summaryProp, session, events, hasMore, has_more, offset = 0, selectedEventId, onLoadOlder, onLoadMore, onLoadEventRaw, onSelectEvent, onInspectEvent, className }: TimelineWorkspaceProps): React.JSX.Element {
  const { language, t } = useI18n();
  const summary = summaryProp ?? session;
  const scrollRef = useRef<HTMLDivElement>(null);
  const [followTail, setFollowTail] = useState(true);
  const [newEventCount, setNewEventCount] = useState(0);
  const previousCount = useRef(events.length);
  const previousSessionId = useRef<string | undefined>(summary?.id);
  const suppressAutoPauseUntil = useRef(0);
  const [selectedEvent, setSelectedEvent] = useState<CanonicalEvent | null>(null);
  const [errorIndex, setErrorIndex] = useState(0);
  const [context, setContext] = useState<{ x: number; y: number; event: CanonicalEvent } | null>(null);
  const virtualizer = useVirtualizer({
    count: events.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 92,
    overscan: 8,
  });
  const virtualItems = virtualizer.getVirtualItems();
  const visibleItems = virtualItems.length > 0 ? virtualItems : events.slice(0, 60).map((_, index) => ({ index, key: String(index), start: index * 92, size: 92, end: (index + 1) * 92 }));
  const errors = useMemo(() => events.filter((item) => item.status === 'error' || item.compatibility === 'parse-error'), [events]);
  const toolCalls = useMemo(() => events.filter((item) => item.tool_name), [events]);

  const updateScrollState = (): void => {
    const element = scrollRef.current;
    if (!element) return;
    if (performance.now() < suppressAutoPauseUntil.current) return;
    const distance = element.scrollHeight - element.scrollTop - element.clientHeight;
    const nextAtBottom = distance <= 24;
    if (!nextAtBottom && followTail) {
      setFollowTail(false);
    } else if (nextAtBottom) {
      setNewEventCount(0);
    }
  };

  useEffect(() => {
    if (summary?.id !== previousSessionId.current) {
      previousSessionId.current = summary?.id;
      previousCount.current = events.length;
      setNewEventCount(0);
      if (events.length > 0 && !selectedEventId) {
        virtualizer.scrollToIndex(0, { align: 'start', behavior: 'auto' });
      }
      return;
    }
    if (events.length <= previousCount.current) {
      previousCount.current = events.length;
      return;
    }
    const wasInitialPopulate = previousCount.current === 0;
    const added = events.length - previousCount.current;
    previousCount.current = events.length;
    if (wasInitialPopulate && summary?.status !== 'active') {
      return;
    }
    if (followTail) {
      suppressAutoPauseUntil.current = performance.now() + 250;
      virtualizer.scrollToIndex(events.length - 1, { align: 'end', behavior: 'auto' });
      const el = scrollRef.current;
      if (el) el.scrollTop = el.scrollHeight;
      setNewEventCount(0);
    } else {
      setNewEventCount((count) => count + added);
    }
  }, [events.length, followTail, selectedEventId, summary?.id, summary?.status, virtualizer]);

  const jumpToBottom = (): void => {
    if (events.length === 0) return;
    setFollowTail(true);
    setNewEventCount(0);
    suppressAutoPauseUntil.current = performance.now() + 250;
    virtualizer.scrollToIndex(events.length - 1, { align: 'end', behavior: 'smooth' });
  };

  useEffect(() => {
    if (!selectedEventId) return;
    const index = events.findIndex((item) => item.id === selectedEventId);
    if (index >= 0) {
      const target = events[index];
      if (target) setSelectedEvent(target);
      virtualizer.scrollToIndex(index, { align: 'center', behavior: 'auto' });
    }
  }, [events, selectedEventId, virtualizer]);

  const handleSelect = (item: CanonicalEvent): void => {
    setSelectedEvent(item);
    onSelectEvent?.(item);
  };

  const jumpError = (direction: number): void => {
    if (errors.length === 0) return;
    const next = (errorIndex + direction + errors.length) % errors.length;
    setErrorIndex(next);
    const target = errors[next];
    if (target) handleSelect(target);
  };

  const unknownTime = t('unknownTime');
  const unknownMetric = t('statusUnknown');

  return <section className={`asv-timeline-workspace${className ? ` ${className}` : ''}`}>
    <header className="asv-timeline-header">
      <div className="asv-timeline-title"><h2>{summary?.title ?? t('executionTimeline')}</h2><span className="asv-session-id">{summary?.id ?? t('noSessionSelected')}</span></div>
      <div className="asv-timeline-metrics" aria-label={t('sessionMetricsAria')}>
        <span>{t('metricStatus')} <strong>{summary?.status ?? 'unknown'}</strong></span><span>{t('metricModel')} <strong>{summary?.model ?? unknownMetric}</strong></span>
        <span>{t('metricEvents')} <strong>{metricValue(summary?.event_count ?? events.length, unknownMetric)}</strong></span><span>{t('metricToolCalls')} <strong>{metricValue(summary?.tool_calls ?? toolCalls.length, unknownMetric)}</strong></span>
        <span>{t('metricErrors')} <strong>{metricValue(summary?.errors ?? errors.length, unknownMetric)}</strong></span><span>{t('metricTokens')} <strong>{metricValue(summary?.token_total, unknownMetric)}</strong></span><span>{t('metricInput')} <strong>{metricValue(summary?.token_input, unknownMetric)}</strong></span><span>{t('metricOutput')} <strong>{metricValue(summary?.token_output, unknownMetric)}</strong></span>
      </div>
    </header>
    <div className="asv-timeline-actions">
      <Button size="sm" variant="ghost" onClick={() => { const first = errors[0]; if (first) handleSelect(first); }}>{t('actionErrors')}</Button>
      <Button size="sm" variant="ghost" aria-label={t('actionPrevError')} onClick={() => jumpError(-1)}>{t('actionPrevError')}</Button>
      <Button size="sm" variant="ghost" aria-label={t('actionNextError')} onClick={() => jumpError(1)}>{t('actionNextError')}</Button>
      <Button size="sm" variant="ghost" onClick={() => { const first = toolCalls[0]; if (first) handleSelect(first); }}>{t('actionToolCalls')}</Button>
      <Button size="sm" variant={followTail ? 'primary' : 'secondary'} onClick={() => { if (!followTail) jumpToBottom(); else setFollowTail(false); }}>{followTail ? t('followTailOn') : t('followTailOff')}</Button>
      {offset > 0 && onLoadOlder ? <Button size="sm" variant="ghost" onClick={onLoadOlder}>{t('loadOlder')}</Button> : null}
      {(hasMore ?? has_more) && onLoadMore ? <Button size="sm" variant="ghost" onClick={onLoadMore}>{t('loadMore')}</Button> : null}
    </div>
    <div className="asv-timeline-scroll" ref={scrollRef} onScroll={updateScrollState} onClick={() => setContext(null)}>
      <div className="asv-timeline-virtual" style={{ height: `${virtualizer.getTotalSize() || events.length * 92}px` }}>
        {visibleItems.map((virtualRow) => {
          const item = events[virtualRow.index];
          if (!item) return null;
          const active = selectedEvent?.id === item.id;
          return <article key={item.id} data-index={virtualRow.index} ref={virtualizer.measureElement} className={`asv-timeline-row${active ? ' is-selected' : ''}`} style={{ transform: `translateY(${virtualRow.start}px)` }} onClick={() => handleSelect(item)} onContextMenu={(click) => { click.preventDefault(); click.stopPropagation(); setContext({ x: click.clientX, y: click.clientY, event: item }); }}>
            <div className={`asv-timeline-status is-${item.status}`} aria-label={t('eventStatusAria', { status: item.status })}>{item.status === 'error' ? '×' : ''}</div>
            <div className="asv-timeline-card">
              <div className="asv-timeline-meta"><span className="asv-ordinal">#{item.ordinal}</span><time>{formatTime(item.timestamp, unknownTime, language)}</time><span className="asv-actor">{item.actor}</span><span className="asv-kind">{item.tool_name ?? item.kind}</span>{item.compatibility !== 'supported' ? <span className={`asv-compatibility is-${item.compatibility}`}>{item.compatibility}</span> : null}</div>
              <EventPreview event={item} />
              <Tooltip content={`${item.source.file}:${item.source.line} · ${item.source.byte_offset}`}><span className="asv-source">{item.source.file}:{item.source.line} · {item.source.byte_offset}</span></Tooltip>
              {active ? <ExpandedEventDetail event={item} {...(onLoadEventRaw ? { onLoadEventRaw } : {})} /> : null}
            </div>
          </article>;
        })}
      </div>
      {newEventCount > 0 ? <button type="button" className="asv-follow-tail-pill" onClick={jumpToBottom}>{t('newEventsJump', { count: newEventCount })}</button> : null}
    </div>
    {context ? <ContextMenu open x={context.x} y={context.y} items={[{ id: 'copy', label: t('ctxCopySummary') }, { id: 'details', label: t('ctxInspectDetails') }, { id: 'raw', label: t('ctxInspectRaw') }]} onClose={() => setContext(null)} onSelect={(item) => { if (item.id === 'copy') { void navigator.clipboard?.writeText(sanitizeClipboardText(context.event.summary)); } else { onInspectEvent?.(context.event); } }} /> : null}
  </section>;
}
