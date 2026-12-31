import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Button, Dialog, Drawer, Icon, Tabs, Toast, Toolbar } from '@asv/ui';
import { createInMemorySessionViewerClient, createSessionViewerClient } from './services';
import type { SessionViewerClient } from './services';
import type { AppStateDto, CanonicalEvent, SessionSummary, StatsOverview } from './types';
import { useAppPreferences, useAsyncQuery, useGlobalShortcuts, useSessionDetail } from './hooks';
import { SessionSidebar } from './features/sessions';
import { GlobalSearchPanel } from './features/search';
import { TimelineWorkspace } from './features/timeline';
import { MultiAgentPanel } from './features/agents';
import { EventInspectorPanel } from './features/inspector';
import { AnalyticsDashboard } from './features/analytics';
import { SettingsDialog } from './features/settings';
import { ExportPreviewDialog } from './features/export';
import { LanguageProvider, translate, type MessageKey } from './i18n';
import './App.css';

const LazyFlowGraphView = lazy(() =>
  import('./features/visualizations').then((mod) => ({ default: mod.FlowGraphView })),
);
const LazySwimlaneView = lazy(() =>
  import('./features/visualizations').then((mod) => ({ default: mod.SwimlaneView })),
);
const LazyWaterfallView = lazy(() =>
  import('./features/visualizations').then((mod) => ({ default: mod.WaterfallView })),
);
const LazyFileChangesView = lazy(() =>
  import('./features/visualizations').then((mod) => ({ default: mod.FileChangesView })),
);
const LazyActivityView = lazy(() =>
  import('./features/visualizations').then((mod) => ({ default: mod.ActivityView })),
);
const LazyComponentGallery = lazy(() =>
  import('./features/gallery').then((mod) => ({ default: mod.ComponentGallery })),
);

export type WorkspaceView = 'timeline' | 'agents' | 'analytics' | 'flow' | 'swimlanes' | 'waterfall' | 'files' | 'activity' | 'gallery';

const DETAIL_PAGE_LIMIT = 500;

export interface AppProps {
  client?: SessionViewerClient;
}

const createSampleClient = (): SessionViewerClient => {
  const sampleSession: SessionSummary = {
    id: 'sample-session-001',
    title: 'Sample sanitized session (preview mode)',
    cwd_display: '<USER_HOME>/workspace/demo-app',
    model: 'sample-model',
    status: 'completed',
    started_at: '2026-05-01T09:00:00Z',
    updated_at: '2026-05-01T09:03:00Z',
    event_count: 3,
    tool_calls: 1,
    errors: 0,
    token_total: 70,
    token_input: 42,
    token_output: 28,
    source_file: 'fixtures/sanitized/basic/rollout-basic.jsonl',
    compatibility: 'supported',
  };
  const sampleEvents: CanonicalEvent[] = [
    {
      id: 'sample-evt-1',
      session_id: sampleSession.id,
      turn_id: 'turn-1',
      ordinal: 0,
      timestamp: '2026-05-01T09:00:00Z',
      kind: 'response_item',
      record_type: 'response_item',
      payload_type: 'message',
      actor: 'user',
      status: 'success',
      tool_name: null,
      summary: 'Inspect the demo fixture and summarize its status.',
      source: { file: sampleSession.source_file, line: 3, byte_offset: 320 },
      compatibility: 'supported',
      compatibility_reason: null,
      data: { role: 'user' },
      extensions: {},
      raw: { note: 'Sample sanitized fixture record' },
    },
    {
      id: 'sample-evt-2',
      session_id: sampleSession.id,
      turn_id: 'turn-1',
      ordinal: 1,
      timestamp: '2026-05-01T09:01:00Z',
      kind: 'response_item',
      record_type: 'response_item',
      payload_type: 'custom_tool_call',
      actor: 'assistant',
      status: 'success',
      tool_name: 'apply_patch',
      summary: 'apply_patch: *** Update File: src/demo.ts',
      source: { file: sampleSession.source_file, line: 9, byte_offset: 1120 },
      compatibility: 'supported',
      compatibility_reason: null,
      data: { arguments: { patch: '*** Begin Patch\n*** Update File: src/demo.ts\n@@\n-export const status = "old";\n+export const status = "fixture";\n*** End Patch' } },
      extensions: {},
      raw: { tool: 'apply_patch' },
    },
    {
      id: 'sample-evt-3',
      session_id: sampleSession.id,
      turn_id: 'turn-1',
      ordinal: 2,
      timestamp: '2026-05-01T09:03:00Z',
      kind: 'event_msg',
      record_type: 'event_msg',
      payload_type: 'task_complete',
      actor: 'system',
      status: 'success',
      tool_name: null,
      summary: 'Fixture inspection completed.',
      source: { file: sampleSession.source_file, line: 16, byte_offset: 2048 },
      compatibility: 'supported',
      compatibility_reason: null,
      data: { status: 'completed' },
      extensions: {},
      raw: { status: 'completed' },
    },
  ];
  return createInMemorySessionViewerClient({
    appState: {
      version: '0.1.0-sample',
      platform: 'sample',
      codex_home_display: 'fixtures/sanitized (sample preview)',
      diagnostics: {
        codex_home_display: 'fixtures/sanitized (sample preview)',
        index_db_ready: true,
        indexed_sessions: 1,
        indexed_events: sampleEvents.length,
        parse_errors: 0,
        unknown_events: 0,
        last_error: null,
        parser_version: 'codex-v1',
      },
      indexing_in_progress: false,
    },
    sessions: [sampleSession],
    details: [{ summary: sampleSession, events: sampleEvents, total_events: sampleEvents.length, offset: 0, has_more: false, subagents: [] }],
    stats: {
      total_sessions: 1,
      total_events: sampleEvents.length,
      total_errors: 0,
      token_input: 42,
      token_output: 28,
      token_total: 70,
      unknown_token_sessions: 0,
      models: [{ model: 'sample-model', sessions: 1, token_input: 42, token_output: 28, token_total: 70 }],
      tools: [{ tool_name: 'apply_patch', calls: 1, errors: 0 }],
    },
  });
};

const emptyStats: StatsOverview = {
  total_sessions: 0,
  total_events: 0,
  total_errors: 0,
  token_input: null,
  token_output: null,
  token_total: null,
  unknown_token_sessions: 0,
  models: [],
  tools: [],
};

const detectViewportWidth = (): number => (typeof window !== 'undefined' ? window.innerWidth : 1280);
const isTauriRuntime = (): boolean => typeof window !== 'undefined' && window.__TAURI_INTERNALS__ !== undefined;
const isWindowsHost = (): boolean => typeof navigator !== 'undefined' && navigator.userAgent.toLowerCase().includes('windows');

export function App({ client: injectedClient }: AppProps = {}): React.JSX.Element {
  const [sampleMode, setSampleMode] = useState(false);
  const { client, transportError } = useMemo<{ client: SessionViewerClient | null; transportError: string | null }>(() => {
    if (injectedClient) return { client: injectedClient, transportError: null };
    if (sampleMode) return { client: createSampleClient(), transportError: null };
    try {
      return { client: createSessionViewerClient(), transportError: null };
    } catch (error) {
      return {
        client: null,
        transportError: error instanceof Error ? error.message : 'No session viewer backend is available.',
      };
    }
  }, [injectedClient, sampleMode]);

  const {
    preferences,
    setLanguage,
    setTheme,
    setReducedMotionPreference,
    setUiScale,
    setSidebarWidth,
    setInspectorWidth,
    setFollowTail,
  } = useAppPreferences();

  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>): string =>
      translate(preferences.language, key, vars),
    [preferences.language],
  );
  const toggleLanguage = useCallback(() => {
    setLanguage(preferences.language === 'en' ? 'zh-CN' : 'en');
  }, [preferences.language, setLanguage]);

  const [viewportWidth, setViewportWidth] = useState(detectViewportWidth);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [sidebarDrawerOpen, setSidebarDrawerOpen] = useState(false);
  const [inspectorOpen, setInspectorOpen] = useState(() => detectViewportWidth() >= 960);
  const [view, setView] = useState<WorkspaceView>('timeline');
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const [selectedEvent, setSelectedEvent] = useState<CanonicalEvent | null>(null);
  const [detailOffset, setDetailOffset] = useState(0);
  const [searchOpen, setSearchOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const [refreshToken, setRefreshToken] = useState(0);
  const [appState, setAppState] = useState<AppStateDto | undefined>();
  const [knownSessions, setKnownSessions] = useState<SessionSummary[]>([]);
  const [toast, setToast] = useState<{ message: string; kind: 'info' | 'success' | 'error' } | null>(null);
  const [isMaximized, setIsMaximized] = useState(false);

  const inspectorDragStart = useRef<{ x: number; width: number } | null>(null);
  const hasTauriWindowControls = isTauriRuntime() && isWindowsHost();
  const compactWindow = viewportWidth < 960;
  const drawerInspector = viewportWidth < 1120;

  useEffect(() => {
    const onResize = (): void => setViewportWidth(window.innerWidth);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  useEffect(() => {
    document.documentElement.style.setProperty('--asv-ui-scale', `${preferences.uiScale}%`);
    document.documentElement.style.fontSize = `${(13 * preferences.uiScale) / 100}px`;
    const internals = window.__TAURI_INTERNALS__;
    if (internals) {
      void internals.invoke<void>('set_ui_scale', { scale: preferences.uiScale }).catch(() => undefined);
    }
  }, [preferences.uiScale]);

  useEffect(() => {
    const onMove = (event: PointerEvent): void => {
      if (!inspectorDragStart.current) return;
      const next = inspectorDragStart.current.width + (inspectorDragStart.current.x - event.clientX);
      setInspectorWidth(next);
    };
    const onUp = (): void => {
      inspectorDragStart.current = null;
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
  }, [setInspectorWidth]);

  const detailParams = useMemo(
    () => (selectedSessionId ? { session_id: selectedSessionId, offset: detailOffset, limit: DETAIL_PAGE_LIMIT } : null),
    [selectedSessionId, detailOffset],
  );

  const fallbackClient = useMemo(() => createInMemorySessionViewerClient(), []);
  const activeClient = client ?? fallbackClient;

  const detailQuery = useSessionDetail(activeClient, client && detailParams ? detailParams : null);
  const loadStats = useCallback(
    (signal: AbortSignal) => activeClient.getStatsOverview(signal),
    [activeClient],
  );
  const statsQuery = useAsyncQuery<StatsOverview>(
    loadStats,
    { enabled: client !== null, dependencies: [activeClient, refreshToken] },
  );

  const { refetch: refetchDetail } = detailQuery;
  const { refetch: refetchStats } = statsQuery;
  const selectedSessionIdRef = useRef<string | null>(selectedSessionId);
  selectedSessionIdRef.current = selectedSessionId;
  const viewRef = useRef<WorkspaceView>(view);
  viewRef.current = view;
  const compactRef = useRef<boolean>(compactWindow);
  compactRef.current = compactWindow;
  const lastStatsRefreshRef = useRef<number>(0);

  useEffect(() => {
    if (!client) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let compactTimer: number | undefined;
    void client.subscribeArchiveUpdates((batch) => {
      if (disposed) return;
      setAppState((current) => (current ? { ...current, indexing_in_progress: batch.indexing_in_progress } : current));
      const hasChanges = batch.added_sessions > 0 || batch.new_events > 0 || batch.updated_session_ids.length > 0;
      if (hasChanges || !batch.indexing_in_progress) {
        const now = Date.now();
        if (!batch.indexing_in_progress || viewRef.current === 'analytics' || now - lastStatsRefreshRef.current >= 2000) {
          lastStatsRefreshRef.current = now;
          refetchStats();
        }
        const currentId = selectedSessionIdRef.current;
        if (currentId && batch.updated_session_ids.includes(currentId)) {
          refetchDetail();
        }
        if (compactRef.current && compactTimer === undefined) {
          compactTimer = window.setTimeout(() => {
            compactTimer = undefined;
            if (!disposed) setRefreshToken((token) => token + 1);
          }, batch.indexing_in_progress ? 500 : 0);
        }
      }
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    }).catch(() => undefined);
    return () => {
      disposed = true;
      if (compactTimer !== undefined) window.clearTimeout(compactTimer);
      unlisten?.();
    };
  }, [client, refetchDetail, refetchStats]);

  const activeSession = useMemo(() => {
    const fromDetail = detailQuery.data?.summary;
    if (fromDetail) return fromDetail;
    return knownSessions.find((session) => session.id === selectedSessionId) ?? undefined;
  }, [detailQuery.data?.summary, knownSessions, selectedSessionId]);

  const selectSession = useCallback((sessionId: string) => {
    setSelectedSessionId(sessionId);
    setDetailOffset(0);
    setSelectedEvent(null);
    setSidebarDrawerOpen(false);
  }, []);

  const loadedDetailEventCountRef = useRef<number | undefined>(undefined);
  loadedDetailEventCountRef.current = detailQuery.data?.total_events;

  const handleSessionsLoaded = useCallback((loaded: SessionSummary[], state: AppStateDto) => {
    setKnownSessions(loaded);
    setAppState(state);
    const activeId = selectedSessionIdRef.current;
    if (activeId) {
      const updated = loaded.find((item) => item.id === activeId);
      if (updated && loadedDetailEventCountRef.current !== undefined && updated.event_count !== loadedDetailEventCountRef.current) {
        refetchDetail();
      }
    }
    setSelectedSessionId((current) => {
      if (current && loaded.some((item) => item.id === current)) return current;
      return loaded[0]?.id ?? null;
    });
  }, [refetchDetail]);

  useEffect(() => {
    if (!client || !compactWindow) return;
    const controller = new AbortController();
    void Promise.all([
      client.getAppState(controller.signal),
      client.listSessions({ limit: 200 }, controller.signal),
    ])
      .then(([state, result]) => {
        if (!controller.signal.aborted) {
          handleSessionsLoaded(result.sessions, state);
        }
      })
      .catch(() => undefined);
    return () => controller.abort();
  }, [client, compactWindow, handleSessionsLoaded, refreshToken]);

  const handleRefresh = useCallback(() => {
    if (!client) return;
    setRefreshToken((token) => token + 1);
    refetchDetail();
    refetchStats();
    setToast({ message: t('refresh'), kind: 'info' });
  }, [client, refetchDetail, refetchStats, t]);

  const handleLoadEventRaw = useCallback(
    (sessionId: string, eventId: string) =>
      client
        ? client.getEventRaw(sessionId, eventId)
        : Promise.reject(new Error(t('localBackendRequired'))),
    [client, t],
  );

  const handleEscape = useCallback(() => {
    if (exportOpen) { setExportOpen(false); return; }
    if (settingsOpen) { setSettingsOpen(false); return; }
    if (searchOpen) { setSearchOpen(false); return; }
    if (sidebarDrawerOpen) { setSidebarDrawerOpen(false); return; }
    if (inspectorOpen && drawerInspector) { setInspectorOpen(false); }
  }, [drawerInspector, exportOpen, inspectorOpen, searchOpen, settingsOpen, sidebarDrawerOpen]);

  const handleMoveSelection = useCallback((direction: 'up' | 'down') => {
    const events = detailQuery.data?.events ?? [];
    if (events.length === 0) return;
    const currentIndex = selectedEvent ? events.findIndex((item) => item.id === selectedEvent.id) : -1;
    const delta = direction === 'down' ? 1 : -1;
    const nextIndex = currentIndex === -1
      ? (direction === 'down' ? 0 : events.length - 1)
      : Math.min(events.length - 1, Math.max(0, currentIndex + delta));
    const nextEvent = events[nextIndex];
    if (nextEvent) {
      setSelectedEvent(nextEvent);
      setInspectorOpen(true);
    }
  }, [detailQuery.data?.events, selectedEvent]);

  const shortcutOptions = useMemo(() => ({
    onSearch: () => setSearchOpen(true),
    onToggleSidebar: () => {
      if (compactWindow) setSidebarDrawerOpen((open) => !open);
      else setSidebarCollapsed((collapsed) => !collapsed);
    },
    onToggleInspector: () => setInspectorOpen((open) => !open),
    onRefresh: handleRefresh,
    onExport: () => { if (selectedSessionId) setExportOpen(true); },
    onEscape: handleEscape,
    onMoveSelection: handleMoveSelection,
  }), [compactWindow, handleEscape, handleMoveSelection, handleRefresh, selectedSessionId]);

  useGlobalShortcuts(shortcutOptions);

  const invokeWindow = (cmd: 'minimize' | 'toggle_maximize' | 'close'): void => {
    const internals = window.__TAURI_INTERNALS__;
    if (!internals) return;
    void internals.invoke<boolean | void>(`plugin:window|${cmd}`, { label: 'main' })
      .then(() => internals.invoke<boolean>('plugin:window|is_maximized', { label: 'main' }))
      .then((maxed) => { if (typeof maxed === 'boolean') setIsMaximized(maxed); })
      .catch(() => undefined);
  };

  if (!client) {
    return (
      <LanguageProvider language={preferences.language}>
        <div className="asv-app-root">
          <Toolbar className="asv-app-toolbar" data-tauri-drag-region>
            <div className="asv-toolbar-left" data-tauri-drag-region>
              <strong className="asv-brand-title">{t('appName')}</strong>
            </div>
            <div className="asv-toolbar-right">
              <Button size="sm" variant="ghost" className="asv-lang-toggle" onClick={toggleLanguage} aria-label={t('switchLanguageAria')}>{t('langToggleLabel')}</Button>
            </div>
          </Toolbar>
          <main className="asv-offline-shell">
            <section className="asv-offline-card" role="alert">
              <h1>{t('localBackendRequired')}</h1>
              <p>{transportError}</p>
              <p>{t('localBackendBody')}</p>
              <div className="asv-empty-actions">
                <Button variant="primary" onClick={() => setSampleMode(true)}>{t('previewBuiltInSample')}</Button>
              </div>
            </section>
          </main>
        </div>
      </LanguageProvider>
    );
  }

  const loadedEvents = detailQuery.data?.events ?? [];
  const loadedSubagents = detailQuery.data?.subagents ?? [];
  const activeInspectorEvent = selectedEvent ?? loadedEvents[0] ?? null;

  const sidebarProps = {
    client,
    ...(selectedSessionId ? { selectedSessionId } : {}),
    onSelectSession: selectSession,
    width: preferences.sidebarWidth,
    onWidthChange: setSidebarWidth,
    refreshToken,
    onSessionsLoaded: handleSessionsLoaded,
  };

  const viewItems = [
    { id: 'timeline', label: t('navTimeline') },
    { id: 'agents', label: t('navAgents') },
    { id: 'analytics', label: t('navAnalytics') },
    { id: 'flow', label: t('navFlow') },
    { id: 'swimlanes', label: t('navLanes') },
    { id: 'waterfall', label: t('navWaterfall') },
    { id: 'files', label: t('navFiles') },
    { id: 'activity', label: t('navActivity') },
    { id: 'gallery', label: t('navGallery') },
  ];

  const handleJump = (sessionId: string, eventId: string): void => {
    setSearchOpen(false);
    setView('timeline');
    if (sessionId !== selectedSessionId) {
      setSelectedSessionId(sessionId);
      setDetailOffset(0);
    }
    const found = loadedEvents.find((item) => item.id === eventId);
    if (found) {
      setSelectedEvent(found);
      setInspectorOpen(true);
    }
  };

  return (
    <LanguageProvider language={preferences.language}>
    <div className="asv-app-root">
      <Toolbar className={`asv-app-toolbar${hasTauriWindowControls ? ' has-window-controls' : ''}`} data-tauri-drag-region>
        <div className="asv-toolbar-left" data-tauri-drag-region>
          {compactWindow ? (
            <Button size="sm" variant="ghost" aria-label={t('toggleSessionListAria')} onClick={() => setSidebarDrawerOpen((open) => !open)}>{t('sessions')}</Button>
          ) : null}
          <strong className="asv-brand-title" data-tauri-drag-region>{t('appName')}</strong>
          {activeSession ? <span className="asv-toolbar-breadcrumb" title={activeSession.title}>{activeSession.title}</span> : null}
          {sampleMode ? <span className="asv-sample-pill">{t('sampleFixturePreview')}</span> : null}
        </div>
        <div className="asv-toolbar-views">
          <Tabs items={viewItems} value={view} onChange={(next) => setView(next as WorkspaceView)} />
        </div>
        <div className="asv-toolbar-right">
          <Button size="sm" variant="secondary" onClick={() => setSearchOpen(true)} aria-label={t('globalSearchAria')}>
            <Icon name="search" size={14} />
            <span>{t('search')}</span>
            <kbd className="asv-kbd asv-shortcut-hint">Ctrl+K</kbd>
          </Button>
          <Button size="sm" variant="ghost" onClick={handleRefresh} aria-label={t('refreshArchiveAria')}>{t('refresh')}</Button>
          <Button size="sm" variant="ghost" disabled={!selectedSessionId} onClick={() => setExportOpen(true)} aria-label={t('exportSessionAria')}>{t('export')}</Button>
          <Button size="sm" variant={inspectorOpen ? 'secondary' : 'ghost'} onClick={() => setInspectorOpen((open) => !open)} aria-label={t('toggleInspectorAria')}>{t('inspector')}</Button>
          <Button size="sm" variant="ghost" className="asv-lang-toggle" onClick={toggleLanguage} aria-label={t('switchLanguageAria')}>{t('langToggleLabel')}</Button>
          <Button size="sm" variant="ghost" onClick={() => setSettingsOpen(true)} aria-label={t('openSettingsAria')}>{t('settings')}</Button>
          {hasTauriWindowControls ? (
            <div className="asv-win-controls" aria-label={t('windowControlsAria')}>
              <button type="button" className="asv-win-btn" aria-label={t('minimizeWindowAria')} onClick={() => invokeWindow('minimize')}>
                <Icon name="minus" size={12} />
              </button>
              <button type="button" className="asv-win-btn" aria-label={isMaximized ? t('restoreWindowAria') : t('maximizeWindowAria')} onClick={() => invokeWindow('toggle_maximize')}>
                <Icon name={isMaximized ? 'restore' : 'maximize'} size={12} />
              </button>
              <button type="button" className="asv-win-btn is-close" aria-label={t('closeWindowAria')} onClick={() => invokeWindow('close')}>
                <Icon name="close" size={12} />
              </button>
            </div>
          ) : null}
        </div>
      </Toolbar>

      <div className="asv-workbench-body">
        {!compactWindow ? (
          <SessionSidebar
            {...sidebarProps}
            collapsed={sidebarCollapsed}
            onCollapsedChange={setSidebarCollapsed}
          />
        ) : null}

        <main className="asv-center-stage">
          <div className="asv-center-inner">
            {view === 'timeline' ? (
              selectedSessionId ? (
                <TimelineWorkspace
                  {...(activeSession ? { summary: activeSession } : {})}
                  events={loadedEvents}
                  hasMore={detailQuery.data?.has_more ?? false}
                  offset={detailOffset}
                  selectedEventId={selectedEvent?.id ?? null}
                  onLoadOlder={() => setDetailOffset((current) => Math.max(0, current - DETAIL_PAGE_LIMIT))}
                  onLoadMore={() => setDetailOffset((current) => current + DETAIL_PAGE_LIMIT)}
                  onLoadEventRaw={handleLoadEventRaw}
                  onSelectEvent={(event) => {
                    setSelectedEvent(event);
                    setInspectorOpen(true);
                  }}
                  onInspectEvent={(event) => {
                    setSelectedEvent(event);
                    setInspectorOpen(true);
                  }}
                />
              ) : !appState ? (
                <section className="asv-empty-center">
                  <p>{t('loadingSessions')}</p>
                </section>
              ) : appState.indexing_in_progress ? (
                <section className="asv-empty-center">
                  <h2>{t('indexingBackgroundTitle')}</h2>
                  <p>{t('indexingBackgroundBody')}</p>
                </section>
              ) : (
                <section className="asv-empty-center">
                  <h2>{t('selectSessionHeading')}</h2>
                  <p>{t('selectSessionBody')}</p>
                </section>
              )
            ) : null}

            {view === 'agents' ? (
              selectedSessionId ? (
                <MultiAgentPanel
                  links={loadedSubagents}
                  events={loadedEvents}
                  sessionId={selectedSessionId}
                  onSelectSession={(subagentId) => {
                    setView('timeline');
                    selectSession(subagentId);
                  }}
                  onJumpToEvent={(eventId) => handleJump(selectedSessionId, eventId)}
                />
              ) : (
                <section className="asv-empty-center">
                  <h2>{t('noSessionSelected')}</h2>
                  <p>{t('noSessionSelectedAgents')}</p>
                </section>
              )
            ) : null}

            {view === 'analytics' ? (
              <AnalyticsDashboard
                stats={statsQuery.data ?? emptyStats}
                activeSession={detailQuery.data ?? null}
                onEventJump={handleJump}
              />
            ) : null}

            {view === 'flow' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazyFlowGraphView events={loadedEvents} onSelectEvent={(eventId) => { const event = loadedEvents.find((item) => item.id === eventId); if (event) { setSelectedEvent(event); setInspectorOpen(true); } }} /></Suspense> : null}
            {view === 'swimlanes' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazySwimlaneView events={loadedEvents} onSelectEvent={(eventId) => { const event = loadedEvents.find((item) => item.id === eventId); if (event) { setSelectedEvent(event); setInspectorOpen(true); } }} /></Suspense> : null}
            {view === 'waterfall' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazyWaterfallView events={loadedEvents} onSelectEvent={(eventId) => { const event = loadedEvents.find((item) => item.id === eventId); if (event) { setSelectedEvent(event); setInspectorOpen(true); } }} /></Suspense> : null}
            {view === 'files' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazyFileChangesView events={loadedEvents} onSelectEvent={(eventId) => { const event = loadedEvents.find((item) => item.id === eventId); if (event) { setSelectedEvent(event); setInspectorOpen(true); } }} /></Suspense> : null}
            {view === 'activity' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazyActivityView events={loadedEvents} onSelectEvent={(eventId) => { const event = loadedEvents.find((item) => item.id === eventId); if (event) { setSelectedEvent(event); setInspectorOpen(true); } }} /></Suspense> : null}
            {view === 'gallery' ? <Suspense fallback={<section className="asv-empty-center"><p>{t('loadingSessions')}</p></section>}><LazyComponentGallery /></Suspense> : null}

          </div>
        </main>

        {!drawerInspector && inspectorOpen && activeInspectorEvent ? (
          <aside className="asv-inspector-dock" style={{ width: `${preferences.inspectorWidth}px` }} aria-label={t('eventInspectorAria')}>
            <span
              className="asv-inspector-resizer"
              role="separator"
              aria-orientation="vertical"
              onPointerDown={(event) => {
                inspectorDragStart.current = { x: event.clientX, width: preferences.inspectorWidth };
                (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
              }}
            />
            <div className="asv-inspector-dock-head">
              <span>{t('inspectorTitlePrefix', { ordinal: activeInspectorEvent.ordinal })}</span>
              <Button size="icon" variant="ghost" aria-label={t('collapseInspectorAria')} onClick={() => setInspectorOpen(false)}>
                <Icon name="close" size={14} />
              </Button>
            </div>
            <div className="asv-inspector-dock-body">
              <EventInspectorPanel
                event={activeInspectorEvent}
                {...(selectedSessionId ? { sessionId: selectedSessionId } : {})}
                client={client}
              />
            </div>
          </aside>
        ) : null}
      </div>

      {compactWindow ? (
        <Drawer open={sidebarDrawerOpen} side="left" title={t('sessions')} onClose={() => setSidebarDrawerOpen(false)}>
          <SessionSidebar {...sidebarProps} collapsed={false} />
        </Drawer>
      ) : null}

      {drawerInspector ? (
        <Drawer open={inspectorOpen && activeInspectorEvent !== null} side="right" title={activeInspectorEvent ? t('inspectorTitlePrefix', { ordinal: activeInspectorEvent.ordinal }) : t('inspector')} onClose={() => setInspectorOpen(false)}>
          {activeInspectorEvent ? (
            <EventInspectorPanel
              event={activeInspectorEvent}
              {...(selectedSessionId ? { sessionId: selectedSessionId } : {})}
              client={client}
            />
          ) : null}
        </Drawer>
      ) : null}

      <Dialog open={searchOpen} title={t('searchDialogTitle')} onClose={() => setSearchOpen(false)} className="asv-search-dialog">
        <GlobalSearchPanel client={client} onSelectHit={(sessionId, eventId) => handleJump(sessionId, eventId)} />
      </Dialog>

      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        preferences={preferences}
        diagnostics={appState?.diagnostics ?? null}
        codexHomeDisplay={appState?.codex_home_display ?? null}
        client={client}
        setLanguage={setLanguage}
        setTheme={setTheme}
        setReducedMotionPreference={setReducedMotionPreference}
        setUiScale={setUiScale}
        setFollowTail={setFollowTail}
        onSelectCodexHome={async () => {
          const path = await client.selectCodexHome();
          setRefreshToken((token) => token + 1);
          return path;
        }}
        onRebuildIndex={async () => {
          await client.rebuildIndex();
          setRefreshToken((token) => token + 1);
          setToast({ message: t('toastIndexRebuilt'), kind: 'success' });
        }}
      />

      {selectedSessionId ? (
        <ExportPreviewDialog
          open={exportOpen}
          sessionId={selectedSessionId}
          client={client}
          onClose={() => setExportOpen(false)}
          onExported={() => setToast({ message: t('toastExported'), kind: 'success' })}
        />
      ) : null}

      <footer className="asv-status-bar" aria-label={t('readOnlyLabel')}>
        <button type="button" className="asv-status-source" onClick={() => setSettingsOpen(true)} title={appState?.codex_home_display ?? t('diagnosticsUnavailable')}>
          <span className={`asv-status-dot${appState?.diagnostics.last_error ? ' is-error' : appState?.indexing_in_progress ? ' is-running' : ''}`} aria-hidden="true" />
          <span>{appState?.indexing_in_progress ? t('indexingBackgroundTitle') : t('readOnlyLabel')}</span>
        </button>
        <span>{t('diagIndexedSessions')}: {appState?.diagnostics.indexed_sessions ?? 0}</span>
        <span>{t('diagIndexedEvents')}: {appState?.diagnostics.indexed_events ?? 0}</span>
        <span className="asv-status-spacer" />
        <span>{t('readOnlyStayLocal')}</span>
      </footer>

      {toast ? <Toast message={toast.message} kind={toast.kind} onClose={() => setToast(null)} /> : null}
    </div>
    </LanguageProvider>
  );
}
