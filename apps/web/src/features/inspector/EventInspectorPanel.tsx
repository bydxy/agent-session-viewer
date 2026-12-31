import { useCallback, useEffect, useMemo, useState } from 'react';
import { Button, CodeBlock, DiffViewer, Tabs } from '@asv/ui';
import type { CanonicalEvent, JsonValue } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { useI18n } from '../../i18n';
import './inspector.css';

export interface EventInspectorPanelProps {
  event: CanonicalEvent;
  sessionId?: string;
  client: SessionViewerClient;
  className?: string;
}

const isObject = (value: JsonValue): value is { readonly [key: string]: JsonValue } => typeof value === 'object' && value !== null && !Array.isArray(value);

export const redactJsonValue = (value: JsonValue, key?: string): JsonValue => {
  if (key && /(token|secret|password|api[_-]?key|authorization|cookie)/i.test(key)) return '[REDACTED]';
  if (Array.isArray(value)) return value.map((item) => redactJsonValue(item));
  if (isObject(value)) return Object.fromEntries(Object.entries(value).map(([childKey, childValue]) => [childKey, redactJsonValue(childValue, childKey)]));
  return value;
};

export const redactedJson = (value: JsonValue): string => JSON.stringify(redactJsonValue(value), null, 2);

const findDiffText = (event: CanonicalEvent): string | null => {
  const candidates: JsonValue[] = [event.data];
  if (isObject(event.data)) {
    candidates.push(event.data.patch ?? null, event.data.diff ?? null, event.data.input ?? null, event.data.arguments ?? null);
    if (event.data.arguments && isObject(event.data.arguments)) {
      candidates.push(event.data.arguments.patch ?? null, event.data.arguments.diff ?? null);
    }
  }
  for (const candidate of candidates) {
    if (typeof candidate === 'string' && (candidate.includes('*** Begin Patch') || candidate.split('\n').some((line) => line.startsWith('@@') || line.startsWith('diff --')))) return candidate;
  }
  return event.tool_name === 'apply_patch' ? JSON.stringify(event.data, null, 2) : null;
};

const diffLines = (text: string) => text.split('\n').map((line, index) => ({ type: line.startsWith('+') ? 'add' as const : line.startsWith('-') ? 'del' as const : 'context' as const, text: line, oldLine: index + 1, newLine: index + 1 }));

function ExpandableCode({ code, language = 'text' }: { code: string; language?: string }): React.JSX.Element {
  const { t } = useI18n();
  const [limit, setLimit] = useState(20_000);
  const displayed = code.slice(0, limit);
  const remaining = Math.max(0, code.length - displayed.length);
  return <div className="asv-inspector-code"><CodeBlock code={displayed} language={language} />{remaining > 0 ? <Button size="sm" variant="ghost" onClick={() => setLimit((current) => Math.min(code.length, current + 20_000))}>{t('expandRemainingChars', { count: remaining.toLocaleString() })}</Button> : null}</div>;
}

export function EventInspectorPanel({ event, sessionId = event.session_id, client, className }: EventInspectorPanelProps): React.JSX.Element {
  const { t } = useI18n();
  const [tab, setTab] = useState('overview');
  const [raw, setRaw] = useState<JsonValue | null>(null);
  const [rawError, setRawError] = useState<string | null>(null);
  const [loadingRaw, setLoadingRaw] = useState(false);
  const loadedKey = useMemo(() => `${sessionId}:${event.id}`, [sessionId, event.id]);
  const [fetchedKey, setFetchedKey] = useState<string | null>(null);
  const diffText = useMemo(() => findDiffText(event), [event]);

  useEffect(() => {
    setRaw(null);
    setRawError(null);
    setLoadingRaw(false);
    setFetchedKey(null);
  }, [loadedKey]);

  const loadRaw = useCallback((): (() => void) | undefined => {
    if (fetchedKey === loadedKey || loadingRaw) return undefined;
    let active = true;
    const requestKey = loadedKey;
    setLoadingRaw(true);
    setRawError(null);
    void client.getEventRaw(sessionId, event.id, undefined).then((value) => {
      if (!active || requestKey !== loadedKey) return;
      setRaw(value);
      setFetchedKey(requestKey);
    }).catch((error: unknown) => {
      if (!active || requestKey !== loadedKey) return;
      setRawError(error instanceof Error ? error.message : t('unableToLoadRawJson'));
    }).finally(() => {
      if (active) setLoadingRaw(false);
    });
    return () => { active = false; };
  }, [client, event.id, fetchedKey, loadedKey, loadingRaw, sessionId, t]);

  useEffect(() => {
    if (tab !== 'raw') return;
    return loadRaw();
  }, [loadRaw, tab]);

  return <section className={`asv-inspector-panel${className ? ` ${className}` : ''}`}>
    <div className="asv-inspector-tabs"><Tabs items={[{ id: 'overview', label: t('tabOverview') }, { id: 'payload', label: t('tabPayload') }, { id: 'raw', label: t('tabRawJson') }]} value={tab} onChange={setTab} /></div>
    {tab === 'overview' ? <div className="asv-inspector-overview">
      <dl><dt>{t('fieldEvent')}</dt><dd>{event.id}</dd><dt>{t('fieldActor')}</dt><dd>{event.actor}</dd><dt>{t('fieldKind')}</dt><dd>{event.kind}</dd><dt>{t('fieldStatus')}</dt><dd>{event.status}</dd><dt>{t('fieldCompatibility')}</dt><dd>{event.compatibility}{event.compatibility_reason ? ` · ${event.compatibility_reason}` : ''}</dd><dt>{t('fieldSource')}</dt><dd>{event.source.file}:{event.source.line} · {event.source.byte_offset}</dd><dt>{t('fieldExtensions')}</dt><dd>{isObject(event.extensions) && Object.keys(event.extensions).length > 0 ? Object.keys(event.extensions).join(', ') : t('noneLabel')}</dd></dl>
      <p className="asv-inspector-summary">{event.summary}</p>
    </div> : null}
    {tab === 'payload' ? <div className="asv-inspector-payload">{diffText ? <DiffViewer lines={diffLines(diffText)} /> : <ExpandableCode code={JSON.stringify(event.data, null, 2)} language="json" />}</div> : null}
    {tab === 'raw' ? <div className="asv-inspector-raw">{loadingRaw ? <p>{t('loadingRawJson')}</p> : rawError ? <p role="alert">{rawError}</p> : raw === null ? <Button size="sm" variant="secondary" onClick={() => { loadRaw(); }}>{t('loadRawJson')}</Button> : <ExpandableCode code={redactedJson(raw)} language="json" />}</div> : null}
    <div className="asv-inspector-footer"><Button size="sm" variant="ghost" onClick={() => { void navigator.clipboard?.writeText(redactedJson(raw ?? event.raw)); }}>{t('copyRedactedJson')}</Button></div>
  </section>;
}
