import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Button, CodeBlock, DiffViewer, Tabs } from '@asv/ui';
import type { CanonicalEvent, JsonValue } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { sanitizeJsonValue } from '../../services/redaction';
import { useI18n } from '../../i18n';
import './inspector.css';

export interface EventInspectorPanelProps {
  event: CanonicalEvent;
  sessionId?: string;
  client: SessionViewerClient;
  className?: string;
}

const isObject = (value: JsonValue): value is { readonly [key: string]: JsonValue } => typeof value === 'object' && value !== null && !Array.isArray(value);

export const redactJsonValue = (value: JsonValue, rootPath: readonly string[] = []): JsonValue => sanitizeJsonValue(value, rootPath);

export const redactedJson = (value: JsonValue, rootPath: readonly string[] = []): string => JSON.stringify(redactJsonValue(value, rootPath), null, 2);

const TRUNCATED_PREVIEW_MARKER = '… [truncated ';

const hasTruncatedString = (value: JsonValue): boolean => {
  if (typeof value === 'string') return value.includes(TRUNCATED_PREVIEW_MARKER);
  if (Array.isArray(value)) return value.some(hasTruncatedString);
  if (isObject(value)) return Object.values(value).some(hasTruncatedString);
  return false;
};

const findDiffText = (payload: JsonValue, toolName: string | null): string | null => {
  const candidates: JsonValue[] = [payload];
  if (isObject(payload)) {
    candidates.push(payload.patch ?? null, payload.diff ?? null, payload.input ?? null, payload.arguments ?? null);
    if (payload.arguments && isObject(payload.arguments)) {
      candidates.push(payload.arguments.patch ?? null, payload.arguments.diff ?? null);
    }
  }
  for (const candidate of candidates) {
    if (typeof candidate === 'string' && (candidate.includes('*** Begin Patch') || candidate.split('\n').some((line) => line.startsWith('@@') || line.startsWith('diff --')))) return candidate;
  }
  return toolName === 'apply_patch' ? JSON.stringify(payload, null, 2) : null;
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
  const [rawLoaded, setRawLoaded] = useState(false);
  const [rawError, setRawError] = useState<string | null>(null);
  const [loadingRaw, setLoadingRaw] = useState(false);
  const loadedKey = useMemo(() => `${sessionId}:${event.id}`, [sessionId, event.id]);
  const inFlightKeyRef = useRef<string | null>(null);
  const fetchedKeyRef = useRef<string | null>(null);
  const requestSeqRef = useRef(0);
  const payloadTruncated = useMemo(() => hasTruncatedString(event.data) || hasTruncatedString(event.extensions), [event.data, event.extensions]);
  const fullPayload = useMemo<JsonValue>(() => {
    if (payloadTruncated && isObject(raw) && raw.payload !== undefined) {
      return raw.payload;
    }
    return event.data;
  }, [event.data, payloadTruncated, raw]);
  const safePayload = useMemo(() => sanitizeJsonValue(fullPayload, ['data']), [fullPayload]);
  const diffText = useMemo(() => findDiffText(safePayload, event.tool_name), [event.tool_name, safePayload]);

  useEffect(() => {
    requestSeqRef.current += 1;
    inFlightKeyRef.current = null;
    fetchedKeyRef.current = null;
    setRaw(null);
    setRawLoaded(false);
    setRawError(null);
    setLoadingRaw(false);
    return () => {
      requestSeqRef.current += 1;
      inFlightKeyRef.current = null;
    };
  }, [loadedKey]);

  const loadRaw = useCallback((): void => {
    if (fetchedKeyRef.current === loadedKey || inFlightKeyRef.current === loadedKey) return;
    const requestKey = loadedKey;
    const seq = ++requestSeqRef.current;
    inFlightKeyRef.current = requestKey;
    setLoadingRaw(true);
    setRawError(null);
    void client.getEventRaw(sessionId, event.id, undefined).then((value) => {
      if (requestSeqRef.current !== seq) return;
      fetchedKeyRef.current = requestKey;
      setRaw(value);
      setRawLoaded(true);
    }).catch((error: unknown) => {
      if (requestSeqRef.current !== seq) return;
      setRawError(error instanceof Error ? error.message : t('unableToLoadRawJson'));
    }).finally(() => {
      if (requestSeqRef.current === seq) {
        inFlightKeyRef.current = null;
        setLoadingRaw(false);
      }
    });
  }, [client, event.id, loadedKey, sessionId, t]);

  useEffect(() => {
    if (tab !== 'raw' && !(tab === 'payload' && payloadTruncated)) return;
    loadRaw();
  }, [loadRaw, payloadTruncated, tab]);

  return <section className={`asv-inspector-panel${className ? ` ${className}` : ''}`}>
    <div className="asv-inspector-tabs"><Tabs items={[{ id: 'overview', label: t('tabOverview') }, { id: 'payload', label: t('tabPayload') }, { id: 'raw', label: t('tabRawJson') }]} value={tab} onChange={setTab} /></div>
    {tab === 'overview' ? <div className="asv-inspector-overview">
      <dl><dt>{t('fieldEvent')}</dt><dd>{event.id}</dd><dt>{t('fieldActor')}</dt><dd>{event.actor}</dd><dt>{t('fieldKind')}</dt><dd>{event.kind}</dd><dt>{t('fieldStatus')}</dt><dd>{event.status}</dd><dt>{t('fieldCompatibility')}</dt><dd>{event.compatibility}{event.compatibility_reason ? ` · ${event.compatibility_reason}` : ''}</dd><dt>{t('fieldSource')}</dt><dd>{event.source.file}:{event.source.line} · {event.source.byte_offset}</dd><dt>{t('fieldExtensions')}</dt><dd>{isObject(event.extensions) && Object.keys(event.extensions).length > 0 ? Object.keys(event.extensions).join(', ') : t('noneLabel')}</dd></dl>
      <p className="asv-inspector-summary">{event.summary}</p>
    </div> : null}
    {tab === 'payload' ? <div className="asv-inspector-payload">{diffText ? <DiffViewer lines={diffLines(diffText)} /> : <ExpandableCode code={JSON.stringify(safePayload, null, 2)} language="json" />}</div> : null}
    {tab === 'raw' ? <div className="asv-inspector-raw">{loadingRaw ? <p>{t('loadingRawJson')}</p> : rawError ? <div className="asv-inspector-error"><p role="alert">{rawError}</p><Button size="sm" variant="secondary" onClick={loadRaw}>{t('retry')}</Button></div> : !rawLoaded ? <Button size="sm" variant="secondary" onClick={loadRaw}>{t('loadRawJson')}</Button> : <ExpandableCode code={redactedJson(raw, ['raw'])} language="json" />}</div> : null}
    <div className="asv-inspector-footer"><Button size="sm" variant="ghost" onClick={() => { void navigator.clipboard?.writeText(rawLoaded ? redactedJson(raw, ['raw']) : event.raw !== null ? redactedJson(event.raw, ['raw']) : redactedJson({ id: event.id, session_id: event.session_id, data: event.data, extensions: event.extensions })); }}>{t('copyRedactedJson')}</Button></div>
  </section>;
}
