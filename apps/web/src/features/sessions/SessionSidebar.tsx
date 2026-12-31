import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Button, Input, List, Sidebar, Tabs } from '@asv/ui';
import { useVirtualizer } from '@tanstack/react-virtual';
import type { AppStateDto, CompatibilityStatus, SessionStatus, SessionSummary } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { useI18n } from '../../i18n';
import { groupSessionsByProject, loadProjectPreferences, projectDisplayLabel, saveProjectPreferences, type ProjectPreference } from './projectGrouping';
import './sessions.css';

export interface SessionSidebarProps {
  client: SessionViewerClient;
  selectedSessionId?: string;
  onSelectSession?: (sessionId: string) => void;
  width?: number;
  onWidthChange?: (width: number) => void;
  collapsed?: boolean;
  onCollapsedChange?: (collapsed: boolean) => void;
  refreshToken?: number;
  onSessionsLoaded?: (sessions: SessionSummary[], state: AppStateDto) => void;
}

type StatusFilter = 'all' | SessionStatus;
type CompatibilityFilter = 'all' | 'degraded' | 'parse-error';

const statusForSidebar = (status: SessionStatus): 'neutral' | 'running' | 'success' | 'error' => status === 'active' ? 'running' : status === 'completed' ? 'success' : status === 'error' ? 'error' : 'neutral';
const isDegraded = (compatibility: CompatibilityStatus): boolean => compatibility === 'partial' || compatibility === 'unknown' || compatibility === 'parse-error' || compatibility === 'unsupported';
const isPartialUnknown = (compatibility: CompatibilityStatus): boolean => compatibility === 'partial' || compatibility === 'unknown';
const formatError = (error: unknown, fallback: string): string => error instanceof Error ? error.message : fallback;

const filterSessions = (sessions: SessionSummary[], query: string, status: StatusFilter, compatibility: CompatibilityFilter): SessionSummary[] => {
  const normalized = query.trim().toLowerCase();
  return sessions.filter((session) => {
    const matchesQuery = !normalized || [session.title, session.id, session.cwd_display, session.source_file].some((value) => value.toLowerCase().includes(normalized));
    const matchesStatus = status === 'all' || session.status === status;
    const matchesCompatibility = compatibility === 'all' || (compatibility === 'parse-error' ? session.compatibility === 'parse-error' : isPartialUnknown(session.compatibility));
    return matchesQuery && matchesStatus && matchesCompatibility;
  });
};

const loadAllSessions = async (client: SessionViewerClient, signal: AbortSignal): Promise<SessionSummary[]> => {
  const result: SessionSummary[] = [];
  let cursor: string | undefined;
  do {
    const page = await client.listSessions({ limit: 200, ...(cursor ? { cursor } : {}) }, signal);
    result.push(...page.sessions);
    cursor = page.next_cursor ?? undefined;
  } while (cursor);
  return result;
};

export function SessionSidebar({
  client,
  selectedSessionId,
  onSelectSession,
  width = 260,
  onWidthChange,
  collapsed: collapsedProp,
  onCollapsedChange,
  refreshToken = 0,
  onSessionsLoaded,
}: SessionSidebarProps): React.JSX.Element {
  const { language, t } = useI18n();
  const [appState, setAppState] = useState<AppStateDto | undefined>();
  const [liveIndexing, setLiveIndexing] = useState<boolean | undefined>(undefined);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [query, setQuery] = useState('');
  const [status, setStatus] = useState<StatusFilter>('all');
  const [compatibility, setCompatibility] = useState<CompatibilityFilter>('all');
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [error, setError] = useState<unknown>();
  const [loading, setLoading] = useState(true);
  const [retryToken, setRetryToken] = useState(0);
  const [innerCollapsed, setInnerCollapsed] = useState(false);
  const [projectPreferences, setProjectPreferences] = useState<Record<string, ProjectPreference>>(() => loadProjectPreferences());
  const collapsed = collapsedProp ?? innerCollapsed;
  const requestRef = useRef<AbortController | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const sessionsCountRef = useRef(0);
  const lastLoadAtRef = useRef(0);
  const throttleTimerRef = useRef<number | undefined>(undefined);
  const archiveRevisionRef = useRef(0);

  sessionsCountRef.current = sessions.length;

  const statusLabels: Record<StatusFilter, string> = useMemo(() => ({
    all: t('statusAll'),
    active: t('statusActive'),
    error: t('statusError'),
    completed: t('statusDone'),
    unknown: t('statusUnknown'),
  }), [t]);

  const formatUpdated = (value: string | null): string => {
    if (!value) return t('noTimestamp');
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return t('noTimestamp');
    return new Intl.DateTimeFormat(language === 'zh-CN' ? 'zh-CN' : 'en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    }).format(date);
  };

  const compatibilityLabel = (value: CompatibilityStatus): string =>
    value === 'parse-error' ? t('compatParseErrors') : value;

  const load = useCallback(async (): Promise<void> => {
    lastLoadAtRef.current = Date.now();
    const loadStartRevision = archiveRevisionRef.current;
    requestRef.current?.abort();
    const controller = new AbortController();
    requestRef.current = controller;
    setLoading(true);
    setError(undefined);
    try {
      const [state, loaded] = await Promise.all([client.getAppState(controller.signal), loadAllSessions(client, controller.signal)]);
      if (controller.signal.aborted) return;
      setAppState(state);
      if (archiveRevisionRef.current === loadStartRevision) {
        setLiveIndexing(state.indexing_in_progress);
      }
      setSessions(loaded);
      onSessionsLoaded?.(loaded, state);
      if (state.diagnostics.last_error) setError(new Error(state.diagnostics.last_error));
    } catch (reason: unknown) {
      if (!controller.signal.aborted) setError(reason);
    } finally {
      if (!controller.signal.aborted) setLoading(false);
    }
  }, [client, onSessionsLoaded]);

  useEffect(() => { void load(); return () => requestRef.current?.abort(); }, [load, retryToken, refreshToken]);

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void client.subscribeArchiveUpdates((batch) => {
      if (disposed) return;
      archiveRevisionRef.current += 1;
      setLiveIndexing(batch.indexing_in_progress);
      const hasChanges = batch.added_sessions > 0 || batch.updated_session_ids.length > 0 || batch.new_events > 0;
      if (!batch.indexing_in_progress) {
        if (throttleTimerRef.current !== undefined) {
          window.clearTimeout(throttleTimerRef.current);
          throttleTimerRef.current = undefined;
        }
        void load();
        return;
      }
      if (!hasChanges) return;
      const elapsedSinceLoad = Date.now() - lastLoadAtRef.current;
      if (sessionsCountRef.current === 0 && elapsedSinceLoad >= 450 && throttleTimerRef.current === undefined) {
        void load();
        return;
      }
      if (throttleTimerRef.current === undefined) {
        throttleTimerRef.current = window.setTimeout(() => {
          throttleTimerRef.current = undefined;
          if (!disposed) void load();
        }, 450);
      }
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unsubscribe = cleanup;
    }).catch(() => undefined);
    return () => {
      disposed = true;
      if (throttleTimerRef.current !== undefined) {
        window.clearTimeout(throttleTimerRef.current);
        throttleTimerRef.current = undefined;
      }
      unsubscribe?.();
    };
  }, [client, load]);

  const projectGroups = useMemo(() => groupSessionsByProject(sessions), [sessions]);
  const editProjectPreference = (projectId: string, fallbackLabel: string): void => {
    const existing = projectPreferences[projectId];
    const customName = window.prompt(t('projectNamePrompt'), existing?.custom_name ?? fallbackLabel);
    if (customName === null) return;
    const next = { ...projectPreferences };
    const trimmed = customName.trim();
    next[projectId] = {
      project_id: projectId,
      favorite: existing?.favorite ?? false,
      pinned: existing?.pinned ?? false,
      ...(trimmed ? { custom_name: trimmed } : {}),
      ...(existing?.color ? { color: existing.color } : {}),
    };
    setProjectPreferences(next);
    saveProjectPreferences(next);
  };
  const toggleProjectFavorite = (projectId: string, fallbackLabel: string): void => {
    const existing = projectPreferences[projectId];
    const next = {
      ...projectPreferences,
      [projectId]: {
        project_id: projectId,
        favorite: !(existing?.favorite ?? false),
        pinned: existing?.pinned ?? false,
        ...(existing?.custom_name ? { custom_name: existing.custom_name } : {}),
        ...(existing?.color ? { color: existing.color } : {}),
      },
    };
    if (!existing && fallbackLabel.trim() === '') return;
    setProjectPreferences(next);
    saveProjectPreferences(next);
  };
  const filtered = useMemo(() => {
    const filteredByControls = filterSessions(sessions, query, status, compatibility);
    if (!selectedProjectId) return filteredByControls;
    const selected = projectGroups.find((group) => group.project_id === selectedProjectId);
    if (!selected) return filteredByControls;
    const ids = new Set(selected.sessions.map((session) => session.id));
    return filteredByControls.filter((session) => ids.has(session.id));
  }, [sessions, query, status, compatibility, selectedProjectId, projectGroups]);
  const virtualizer = useVirtualizer({ count: filtered.length, getScrollElement: () => scrollRef.current, estimateSize: () => 70, overscan: 8 });
  const virtualItems = virtualizer.getVirtualItems();
  const rows = virtualItems.length > 0 ? virtualItems : filtered.slice(0, 50).map((_, index) => ({ index, key: index, start: index * 70, size: 70, lane: 0 }));
  const diagnostics = appState?.diagnostics;
  const indexingActive = liveIndexing ?? appState?.indexing_in_progress ?? false;
  const coldStart = !loading && !indexingActive && !error && sessions.length === 0 && !appState?.codex_home_display;
  const explicitError = error ?? (diagnostics?.last_error ? new Error(diagnostics.last_error) : undefined);

  const footer = <div className="session-sidebar-footer-content">
    {!collapsed ? <div className="session-sidebar-body">
      <div className="session-sidebar-controls">
        <Input aria-label={t('searchSessionsPlaceholder')} placeholder={t('searchSessionsPlaceholder')} value={query} onChange={(event) => setQuery(event.target.value)} clearable onClear={() => setQuery('')} />
        <Tabs items={Object.entries(statusLabels).map(([id, label]) => ({ id, label }))} value={status} onChange={(id) => setStatus(id as StatusFilter)} />
        <div className="session-compatibility-filters" role="group" aria-label={t('compatFilterAria')}>
          {(['all', 'degraded', 'parse-error'] as const).map((value) => <Button key={value} size="sm" variant={compatibility === value ? 'secondary' : 'ghost'} aria-pressed={compatibility === value} onClick={() => setCompatibility(value)}>{value === 'all' ? t('compatAll') : value === 'degraded' ? t('compatDegraded') : t('compatParseErrors')}</Button>)}
        </div>
      </div>
      {indexingActive ? <div className="session-indexing" role="status"><span className="session-indexing-dot" aria-hidden="true" /> {t('indexingInProgress', { count: sessions.length })}</div> : null}
      {explicitError ? <div className="session-error-state" role="alert"><strong>{t('unableToLoadSessions')}</strong><span>{formatError(explicitError, t('unableToLoadSessions'))}</span><div className="session-error-actions"><Button size="sm" variant="secondary" onClick={() => setRetryToken((value) => value + 1)}>{t('retry')}</Button><Button size="sm" variant="ghost" onClick={() => { void client.openCodexHome(); }}>{t('openFolder')}</Button></div></div> : null}
      {coldStart ? <div className="session-empty-state"><strong>{t('selectCodexHome')}</strong><span>{t('selectCodexHomeDesc')}</span><span className="session-read-only-banner">{t('readOnlyStayLocal')}</span><Button size="md" variant="primary" onClick={() => { void client.selectCodexHome().then(() => setRetryToken((value) => value + 1)); }}>{t('selectCodexHome')}</Button></div> : null}
      {!explicitError && !coldStart && (loading || indexingActive) && sessions.length === 0 ? <div className="session-loading" role="status">{t('loadingSessions')}</div> : null}
      {!explicitError && !coldStart && !loading && !indexingActive && filtered.length === 0 ? <List items={[]} renderItem={() => null} empty={<div className="session-empty-state session-empty-filtered"><strong>{t('noMatchingSessions')}</strong><span>{t('adjustSearchFilters')}</span></div>} /> : null}
      {projectGroups.length > 0 ? <div className="session-project-tree" role="tree" aria-label={t('projectTreeAria')}>
        <button type="button" className={`session-project-node${selectedProjectId === null ? ' is-selected' : ''}`} onClick={() => setSelectedProjectId(null)} role="treeitem" aria-selected={selectedProjectId === null}><span>{t('allProjects')}</span><small>{sessions.length}</small></button>
        {projectGroups.map((group) => <button key={group.project_id} type="button" className={`session-project-node${selectedProjectId === group.project_id ? ' is-selected' : ''}`} onClick={() => setSelectedProjectId(group.project_id)} onDoubleClick={() => editProjectPreference(group.project_id, group.label)} onContextMenu={(event) => { event.preventDefault(); toggleProjectFavorite(group.project_id, group.label); }} role="treeitem" aria-selected={selectedProjectId === group.project_id} title={t('projectNodeTooltip', { path: group.path_display })}><span>{projectDisplayLabel(group, projectPreferences)}{projectPreferences[group.project_id]?.favorite ? ' ★' : ''}</span><small>{group.session_count}</small></button>)}
      </div> : null}
      <div ref={scrollRef} className="session-virtual-scroll" role="list" aria-label={t('sessionListAria')}>
        <div className="session-virtual-spacer" style={{ height: `${virtualizer.getTotalSize() || rows.length * 70}px` }}>
          {rows.map((virtualRow) => {
            const current = filtered[virtualRow.index];
            if (!current) return null;
            return <div key={current.id} className="session-virtual-row" style={{ transform: `translateY(${virtualRow.start}px)` }}>
              <button type="button" title={`${current.cwd_display}\n${current.source_file}`} className={`session-row${current.id === selectedSessionId ? ' is-selected' : ''}`} role="listitem" onClick={() => onSelectSession?.(current.id)} aria-label={`${current.title} ${statusLabels[current.status]}`}>
                <span className={`session-status-dot is-${statusForSidebar(current.status)}`} aria-hidden="true">{current.status === 'error' ? '×' : ''}</span>
                <span className="session-row-copy"><strong>{current.title}</strong><span className="session-row-meta"><span className="session-status-badge">{statusLabels[current.status]}</span>{isDegraded(current.compatibility) ? <span className="session-compatibility-badge">{compatibilityLabel(current.compatibility)}</span> : null}</span><small>{t('eventsUnit', { count: current.event_count })} · {formatUpdated(current.updated_at ?? current.started_at)}</small></span>
              </button>
            </div>;
          })}
        </div>
      </div>
    </div> : null}
    <div className="session-sidebar-home" title={appState?.codex_home_display ?? t('codexHomeNotSelected')}>{appState?.codex_home_display ?? t('codexHomeNotSelected')}</div>
    <div className="session-sidebar-footer-row"><span className="session-read-only"><span aria-hidden="true">●</span> {t('readOnlyLabel')}</span><Button size="sm" variant="ghost" onClick={() => { void client.rebuildIndex(); }}>{t('rebuildIndex')}</Button></div>
  </div>;

  const handleToggle = (): void => {
    const next = !collapsed;
    if (collapsedProp === undefined) setInnerCollapsed(next);
    onCollapsedChange?.(next);
  };

  const sidebarTitle = <span className="session-sidebar-heading"><span>{t('sessions')}</span><span className="session-sidebar-count">{filtered.length}</span></span>;

  return <Sidebar items={[]} title={sidebarTitle} width={width} {...(onWidthChange ? { onWidthChange } : {})} collapsed={collapsed} onToggle={handleToggle} footer={footer} className="session-sidebar" />;
}
