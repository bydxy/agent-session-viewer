import { useEffect, useMemo, useRef, useState } from 'react';
import { Button, Input } from '@asv/ui';
import { RequestSequencer } from '../../services/errors';
import type { CanonicalEvent, CompatibilityStatus, SearchHit } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { useI18n } from '../../i18n';
import './search.css';

export interface SearchFilterState {
  kind: string;
  actor: string;
  status: string;
  compatibility: string;
}

export const emptySearchFilters: SearchFilterState = { kind: 'all', actor: 'all', status: 'all', compatibility: 'all' };

export interface SearchFilterBarProps {
  value?: SearchFilterState;
  onChange?: (value: SearchFilterState) => void;
  options?: { kinds?: string[]; actors?: string[]; statuses?: string[]; compatibilities?: string[] };
}

export function SearchFilterBar({ value = emptySearchFilters, onChange, options = {} }: SearchFilterBarProps): React.JSX.Element {
  const { t } = useI18n();
  const filterNames: Array<{ key: keyof SearchFilterState; label: string }> = [
    { key: 'kind', label: t('filterKind') },
    { key: 'actor', label: t('filterActor') },
    { key: 'status', label: t('filterStatus') },
    { key: 'compatibility', label: t('filterCompatibility') },
  ];
  const labelForOption = (option: string): string => option === 'all' ? t('compatAll') : option.replaceAll('-', ' ');
  const values: Record<keyof SearchFilterState, string[]> = {
    kind: ['all', ...(options.kinds ?? [])], actor: ['all', ...(options.actors ?? [])], status: ['all', ...(options.statuses ?? [])], compatibility: ['all', ...(options.compatibilities ?? [])],
  };
  const update = (key: keyof SearchFilterState, next: string): void => onChange?.({ ...value, [key]: next });
  return <div className="search-filter-bar" role="group" aria-label={t('searchFiltersAria')}>{filterNames.map(({ key, label }) => <div className="search-filter-group" key={key}><span>{label}</span><div className="search-filter-options">{Array.from(new Set(values[key])).map((option) => <Button key={option} size="sm" variant={value[key] === option ? 'secondary' : 'ghost'} aria-pressed={value[key] === option} onClick={() => update(key, option)}>{labelForOption(option)}</Button>)}</div></div>)}</div>;
}

export interface GlobalSearchPanelProps {
  client: SessionViewerClient;
  sessionId?: string;
  events?: CanonicalEvent[];
  onSelectHit?: (sessionId: string, eventId: string, ordinal: number) => void;
  debounceMs?: number;
}

type DisplayHit = SearchHit & { status?: string };
const EMPTY_EVENTS: CanonicalEvent[] = [];

const eventToHit = (event: CanonicalEvent): DisplayHit => ({ session_id: event.session_id, event_id: event.id, ordinal: event.ordinal, timestamp: event.timestamp, actor: event.actor, kind: event.kind, snippet: event.summary, source: event.source, compatibility: event.compatibility, status: event.status });
const eventMatches = (event: CanonicalEvent, query: string): boolean => {
  const normalized = query.trim().toLowerCase();
  if (!normalized) return true;
  return [event.actor, event.kind, event.status, event.tool_name ?? '', event.summary].some((value) => value.toLowerCase().includes(normalized));
};
const hitMatches = (hit: SearchHit, query: string): boolean => {
  const normalized = query.trim().toLowerCase();
  return !normalized || [hit.actor, hit.kind, hit.snippet].some((value) => value.toLowerCase().includes(normalized));
};
const compatibilityIsMatch = (value: CompatibilityStatus, filter: string): boolean => filter === 'all' || value === filter;

function HighlightedSnippet({ text, query }: { text: string; query: string }): React.JSX.Element {
  const normalized = query.trim();
  if (!normalized) return <>{text}</>;
  const parts: React.ReactNode[] = [];
  const pattern = new RegExp(`(${normalized.replace(/[.*+?^${}()|[\\]\\]/g, '\\$&')})`, 'ig');
  let lastIndex = 0;
  text.replace(pattern, (match, _group: string, offset: number) => {
    if (offset > lastIndex) parts.push(text.slice(lastIndex, offset));
    parts.push(<mark key={`${offset}-${match}`}>{match}</mark>);
    lastIndex = offset + match.length;
    return match;
  });
  if (lastIndex < text.length) parts.push(text.slice(lastIndex));
  return <>{parts}</>;
}

const uniqueOptions = (hits: DisplayHit[], key: 'kind' | 'actor' | 'status' | 'compatibility'): string[] => Array.from(new Set(hits.map((hit) => key === 'status' ? (hit.status ?? 'unknown') : hit[key]))).sort();

export function GlobalSearchPanel({ client, sessionId, events = EMPTY_EVENTS, onSelectHit, debounceMs = 180 }: GlobalSearchPanelProps): React.JSX.Element {
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [filters, setFilters] = useState<SearchFilterState>(emptySearchFilters);
  const [hits, setHits] = useState<DisplayHit[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<unknown>();
  const sequencer = useRef(new RequestSequencer()).current;

  useEffect(() => {
    if (sessionId) {
      setError(undefined);
      setLoading(false);
      setHits(events.filter((event) => eventMatches(event, query)).map(eventToHit));
      return;
    }
    if (!query.trim()) {
      sequencer.cancel();
      setHits([]);
      setError(undefined);
      setLoading(false);
      return;
    }
    const timer = window.setTimeout(() => {
      setLoading(true);
      setError(undefined);
      void sequencer.run((signal) => client.searchSessions({ query, limit: 100 }, signal)).then((result) => {
        if (!result) return;
        setHits(result.hits);
      }).catch((reason: unknown) => setError(reason)).finally(() => setLoading(false));
    }, debounceMs);
    return () => { window.clearTimeout(timer); sequencer.cancel(); };
  }, [client, debounceMs, events, query, sequencer, sessionId]);

  const filteredHits = useMemo(() => hits.filter((hit) => (filters.kind === 'all' || hit.kind === filters.kind) && (filters.actor === 'all' || hit.actor === filters.actor) && (filters.status === 'all' || (hit.status ?? 'unknown') === filters.status) && (filters.compatibility === 'all' || compatibilityIsMatch(hit.compatibility, filters.compatibility)) && (sessionId ? hitMatches(hit, query) : true)), [filters, hits, query, sessionId]);
  const options = useMemo(() => ({ kinds: uniqueOptions(hits, 'kind'), actors: uniqueOptions(hits, 'actor'), statuses: uniqueOptions(hits, 'status'), compatibilities: uniqueOptions(hits, 'compatibility') }), [hits]);

  return <section className="global-search-panel" aria-label={sessionId ? t('searchInSessionAria') : t('globalSearchPanelAria')}>
    <div className="global-search-input"><Input aria-label={t('searchSessionsPlaceholder')} placeholder={sessionId ? t('searchThisSessionPlaceholder') : t('searchSessionsPlaceholder')} value={query} onChange={(event) => setQuery(event.target.value)} clearable onClear={() => setQuery('')} /></div>
    <SearchFilterBar value={filters} onChange={setFilters} options={options} />
    {loading ? <div className="search-state" role="status">{t('searching')}</div> : null}
    {error ? <div className="search-state search-error" role="alert">{t('unableToSearch', { message: error instanceof Error ? error.message : t('unknownError') })}</div> : null}
    {!loading && !error && query.trim() && filteredHits.length === 0 ? <div className="search-state">{t('noMatchingEvents')}</div> : null}
    <div className="search-hit-list" role="list">
      {filteredHits.map((hit) => (
        <div key={`${hit.session_id}:${hit.event_id}:${hit.ordinal}`} role="listitem">
          <button type="button" className="search-hit" aria-label={`${hit.snippet} ${hit.session_id}`} onClick={() => onSelectHit?.(hit.session_id, hit.event_id, hit.ordinal)}>
            <span className="search-hit-head"><span className="search-hit-kind">{hit.kind}</span><span className="search-hit-actor">{hit.actor}</span>{hit.compatibility !== 'supported' ? <span className="search-hit-compatibility">{hit.compatibility}</span> : null}</span>
            <span className="search-hit-snippet"><HighlightedSnippet text={hit.snippet} query={query} /></span>
            <span className="search-hit-source">{t('lineOffsetMeta', { line: hit.source.line, offset: hit.source.byte_offset })}</span>
          </button>
        </div>
      ))}
    </div>
  </section>;
}

export { HighlightedSnippet };
