import { useState } from 'react';
import {
  ActivityHeatmap,
  AgentBadge,
  AgentStatus,
  Button,
  Checkbox,
  CodeBlock,
  CommandOutput,
  ConversationTurn,
  DataFreshness,
  DensityToggle,
  DiagnosticMetric,
  DiffHunk,
  DiffViewer,
  EmptyState,
  ErrorState,
  EventCount,
  FileChangeRow,
  FileTree,
  FilterChip,
  FlowEdge,
  FlowNode,
  Input,
  LanguageToggle,
  LoadingState,
  MiniBarChart,
  MotionToggle,
  ProjectBreadcrumbs,
  ProjectFavoriteToggle,
  ProjectStats,
  ProjectTreeNode,
  ReadOnlyBadge,
  ReasoningBlock,
  RedactionNotice,
  RelativeTime,
  ScanProgress,
  SearchFacet,
  Select,
  SessionCard,
  SessionMeta,
  SettingsRow,
  ShortcutHint,
  SourceHealthBadge,
  Sparkline,
  SwimlaneTrack,
  Switch,
  Tabs,
  ThemeToggle,
  Toast,
  TokenUsage,
  ToolCallCard,
  Tooltip,
  UnassignedSessions,
  WaterfallBar,
} from '@asv/ui';
import { useI18n } from '../../i18n';
import './gallery.css';

export function ComponentGallery(): React.JSX.Element {
  const { language, t } = useI18n();
  const [checked, setChecked] = useState(true);
  const [enabled, setEnabled] = useState(false);
  const [tab, setTab] = useState('core');
  const [query, setQuery] = useState('');
  const [compatValue, setCompatValue] = useState('supported');
  const [favoriteProject, setFavoriteProject] = useState(true);
  const [treeExpanded, setTreeExpanded] = useState(true);
  const [darkPreview, setDarkPreview] = useState(false);
  const [compactPreview, setCompactPreview] = useState(true);
  const [motionPreview, setMotionPreview] = useState(false);
  const [facetActive, setFacetActive] = useState(true);
  const sampleCode = language === 'zh-CN'
    ? '// 只读数据源\nconst status = "read-only";'
    : 'const status = "read-only";';
  const diffLines = language === 'zh-CN'
    ? [
        { type: 'context' as const, text: 'const readOnly = true;', oldLine: 1, newLine: 1 },
        { type: 'add' as const, text: 'const allowMutation = false;', newLine: 2 },
      ]
    : [
        { type: 'context' as const, text: 'const before = true;', oldLine: 1, newLine: 1 },
        { type: 'add' as const, text: 'const after = false;', newLine: 2 },
      ];
  return <section className="asv-gallery" aria-label={t('galleryAria')}>
    <header className="asv-gallery-head"><div><h2>{t('galleryTitle')}</h2><p>{t('galleryDesc')}</p></div><span className="asv-viz-count">C001-C100</span></header>
    <Tabs
      items={[
        { id: 'core', label: t('galleryTabCore') },
        { id: 'data', label: t('galleryTabData') },
        { id: 'matrix', label: t('galleryTabMatrix') },
      ]}
      value={tab}
      onChange={setTab}
    />
    {tab === 'core' ? <div className="asv-gallery-grid">
      <article><h3>{t('galleryButtons')}</h3><div className="asv-gallery-row"><Button variant="primary">{t('galleryPrimary')}</Button><Button variant="secondary">{t('gallerySecondary')}</Button><Button variant="ghost">{t('galleryGhost')}</Button><Button variant="danger">{t('galleryDanger')}</Button></div></article>
      <article><h3>{t('galleryInputSelect')}</h3><Input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t('galleryTypePreview')} clearable onClear={() => setQuery('')} /><Select aria-label={t('gallerySelectAria')} value={compatValue} onChange={setCompatValue} items={[{ id: 'supported', label: t('gallerySupported') }, { id: 'partial', label: t('galleryPartial') }]} /></article>
      <article><h3>{t('galleryStateControls')}</h3><div className="asv-gallery-stack"><Checkbox checked={checked} onChange={(event) => setChecked(event.target.checked)} label={t('galleryKeepSelected')} /><Switch checked={enabled} onChange={setEnabled} label={t('galleryLiveUpdates')} /></div></article>
      <article><h3>{t('galleryFeedback')}</h3><div className="asv-gallery-row"><Tooltip content={t('galleryTooltipText')}><Button>{t('galleryHoverMe')}</Button></Tooltip><ReadOnlyBadge label={t('readOnlyLabel')} /><Toast message={t('galleryReadOnlyToast')} kind="info" /></div></article>
    </div> : tab === 'data' ? <div className="asv-gallery-grid"><article><h3>{t('galleryCodeBlock')}</h3><CodeBlock code={sampleCode} language="typescript" /></article><article><h3>{t('galleryDiffViewer')}</h3><DiffViewer lines={diffLines} /></article></div> : <div className="asv-gallery-grid">
      <article>
        <h3>{t('galleryProjectsGroup')}</h3>
        <ProjectBreadcrumbs items={['CODEX_HOME', t('gallerySampleProject')]} ariaLabel={t('projectTreeAria')} />
        <div className="asv-gallery-row">
          <ProjectTreeNode
            label={t('gallerySampleProject')}
            path="<USER_HOME>/demo"
            selected
            favorite={favoriteProject}
            expanded={treeExpanded}
            expandLabel={t('galleryExpandNode')}
            collapseLabel={t('galleryCollapseNode')}
            onToggle={() => setTreeExpanded((v) => !v)}
          />
          <ProjectFavoriteToggle favorite={favoriteProject} onChange={setFavoriteProject} label={t('galleryFavoriteLabel')} />
        </div>
        <ProjectStats stats={[{ label: t('metricEvents'), value: 42 }, { label: t('metricErrors'), value: 0 }]} />
        <SessionCard title={t('gallerySampleSession')} summary={t('gallerySettingsDesc')} status="success" />
        <SessionMeta project={t('gallerySampleProject')} updated="2026-12-31T08:00:00Z" eventCount={42} unknownProjectLabel={t('statusUnknown')} eventsLabel={t('colEvents')} />
        <UnassignedSessions sessions={[{ id: 'legacy-1', title: t('galleryUnassignedTitle') }]} heading={t('galleryUnassignedHeading')} emptyTitle={t('noMatchingSessions')} />
      </article>

      <article>
        <h3>{t('galleryConversationGroup')}</h3>
        <ConversationTurn role={t('fieldActor')} content={t('gallerySettingsDesc')} ordinal={1} />
        <ReasoningBlock label={t('galleryReasoningLabel')}>{t('galleryReasoningBody')}</ReasoningBlock>
        <ToolCallCard tool="apply_patch" callId="call-01" status={t('eventStatusSuccess')} input="src/main.rs" output="ok" />
        <CommandOutput command="cargo test" output="passed" exitCode={0} exitLabel={t('yes')} />
        <div className="asv-gallery-row">
          <AgentBadge name="codex" kind="main" />
          <AgentStatus status="running" label={t('eventStatusRunning')} />
        </div>
      </article>

      <article>
        <h3>{t('galleryVisualsGroup')}</h3>
        <div className="asv-gallery-row">
          <FlowNode label="apply_patch" kind="tool" selected />
          <FlowEdge label="#1 -> #2" />
        </div>
        <SwimlaneTrack actor="assistant" count={2}><span>#1</span></SwimlaneTrack>
        <WaterfallBar label="exec_command" start={10} duration={45} maxDuration={100} status="success" />
        <FileTree entries={[{ path: 'src/', kind: 'directory', depth: 0 }, { path: 'src/lib.rs', kind: 'file', depth: 1 }]} />
        <FileChangeRow path="src/lib.rs" change="modified" count={1} />
        <DiffHunk header="@@ -1,1 +1,2 @@" lines={['+let verified = true;']} />
      </article>

      <article>
        <h3>{t('gallerySearchTogglesGroup')}</h3>
        <div className="asv-gallery-row">
          <SearchFacet label={t('statusActive')} count={3} active={facetActive} onSelect={() => setFacetActive((v) => !v)} />
          <FilterChip label={t('compatAll')} removeLabel={t('galleryRemoveFilter')} onRemove={() => {}} />
          <SourceHealthBadge state="healthy" label={t('galleryHealthyLabel')} />
          <ShortcutHint shortcut="Ctrl+K" />
        </div>
        <ScanProgress value={100} label={t('galleryScanLabel')} />
        <DiagnosticMetric label={t('diagIndexedSessions')} value={12} hint={t('readOnlyLabel')} />
        <SettingsRow label={t('gallerySettingsTitle')} description={t('gallerySettingsDesc')} control={<ReadOnlyBadge label={t('readOnlyLabel')} />} />
        <div className="asv-gallery-row">
          <ThemeToggle dark={darkPreview} label={t('labelTheme')} onLabel={t('themeDark')} offLabel={t('themeLight')} onChange={setDarkPreview} />
          <LanguageToggle chinese={language === 'zh-CN'} label={t('labelLanguage')} onLabel={t('languageZhCn')} offLabel={t('languageEn')} />
          <DensityToggle compact={compactPreview} label={t('labelUiScale')} onLabel={t('yes')} offLabel={t('no')} onChange={setCompactPreview} />
          <MotionToggle reduced={motionPreview} label={t('labelReducedMotion')} onLabel={t('yes')} offLabel={t('no')} onChange={setMotionPreview} />
        </div>
        <div className="asv-gallery-row">
          <DataFreshness timestamp="2026-12-31T08:00:00Z" updatedLabel={t('galleryRefreshTime')} />
          <EventCount count={42} label={t('colEvents')} />
          <RelativeTime value={t('galleryRefreshTime')} dateTime="2026-12-31T08:00:00Z" />
        </div>
        <TokenUsage input={120} output={80} total={200} inputLabel={t('metricInput')} outputLabel={t('metricOutput')} totalLabel={t('metricTokens')} unknownLabel={t('statusUnknown')} />
        <div className="asv-gallery-row">
          <ActivityHeatmap values={[{ date: '2026-12-30', count: 1 }, { date: '2026-12-31', count: 3 }]} ariaLabel={t('galleryHeatAria')} />
          <MiniBarChart values={[2, 5, 3, 7]} label={t('galleryBarAria')} />
          <Sparkline values={[1, 4, 2, 6]} label={t('galleryTrendAria')} />
        </div>
        <EmptyState title={t('noMatchingSessions')} description={t('adjustSearchFilters')} />
        <LoadingState label={t('searching')} />
        <ErrorState title={t('unableToLoadSessions')} retryLabel={t('retry')} onRetry={() => {}} />
        <aside aria-label={t('galleryRedactionHeading')}>
          <strong>{t('galleryRedactionHeading')}</strong>
          <RedactionNotice text={t('galleryRedactionBody')} />
        </aside>
      </article>
    </div>}
  </section>;
}
