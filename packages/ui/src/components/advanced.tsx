import { useState, type CSSProperties, type ReactNode } from 'react';

const join = (...values: Array<string | false | null | undefined>): string => values.filter(Boolean).join(' ');

export function ProjectTreeNode({ label, path, depth = 0, selected = false, favorite = false, expanded = false, expandLabel, collapseLabel, onSelect, onToggle }: { label: string; path?: string; depth?: number; selected?: boolean; favorite?: boolean; expanded?: boolean; expandLabel?: string; collapseLabel?: string; onSelect?: () => void; onToggle?: () => void }): React.JSX.Element {
  return <div className={join('asv-matrix-row', 'asv-project-tree-node', selected && 'is-selected')} style={{ paddingInlineStart: `calc(var(--asv-space-2) + ${depth} * var(--asv-space-4))` }}><button type="button" className="asv-matrix-icon-button" aria-label={expanded ? (collapseLabel ?? `Collapse ${label}`) : (expandLabel ?? `Expand ${label}`)} onClick={onToggle}>{expanded ? '⌄' : '›'}</button><button type="button" className="asv-matrix-main-button" onClick={onSelect}><strong>{favorite ? '★ ' : ''}{label}</strong>{path ? <small>{path}</small> : null}</button></div>;
}

export function ProjectBreadcrumbs({ items, onSelect, ariaLabel = 'Project path' }: { items: string[]; onSelect?: (item: string, index: number) => void; ariaLabel?: string }): React.JSX.Element {
  return <nav className="asv-matrix-breadcrumbs" aria-label={ariaLabel}>{items.map((item, index) => <span key={`${item}-${index}`}><button type="button" onClick={() => onSelect?.(item, index)}>{item}</button>{index < items.length - 1 ? <span aria-hidden="true">/</span> : null}</span>)}</nav>;
}

export function ProjectFavoriteToggle({ favorite, onChange, label = 'Favorite project' }: { favorite?: boolean; onChange?: (favorite: boolean) => void; label?: string }): React.JSX.Element {
  const [inner, setInner] = useState(false); const value = favorite ?? inner;
  return <button type="button" className={join('asv-matrix-icon-button', value && 'is-active')} aria-pressed={value} aria-label={label} onClick={() => { const next = !value; setInner(next); onChange?.(next); }}>{value ? '★' : '☆'}</button>;
}

export function ProjectStats({ stats }: { stats: Array<{ label: string; value: string | number }> }): React.JSX.Element {
  return <dl className="asv-matrix-stats">{stats.map((stat) => <div key={stat.label}><dt>{stat.label}</dt><dd>{stat.value}</dd></div>)}</dl>;
}

export function UnassignedSessions({ sessions, onSelect, heading = 'Unassigned sessions', emptyTitle = 'No unassigned sessions' }: { sessions: Array<{ id: string; title: string }>; onSelect?: (id: string) => void; heading?: string; emptyTitle?: string }): React.JSX.Element {
  return <section className="asv-matrix-section"><h3>{heading}</h3>{sessions.length === 0 ? <EmptyState title={emptyTitle} /> : <ul className="asv-matrix-list">{sessions.map((session) => <li key={session.id}><button type="button" onClick={() => onSelect?.(session.id)}>{session.title}</button></li>)}</ul>}</section>;
}

export function SessionCard({ title, summary, status = 'neutral', onSelect }: { title: string; summary?: string; status?: 'neutral' | 'running' | 'success' | 'warning' | 'error'; onSelect?: () => void }): React.JSX.Element {
  return <article className={join('asv-matrix-card', `is-${status}`)}><button type="button" className="asv-matrix-card-button" onClick={onSelect}><strong>{title}</strong>{summary ? <p>{summary}</p> : null}</button></article>;
}

export function SessionMeta({ project, updated, eventCount, unknownProjectLabel = 'Unknown project', eventsLabel = 'events' }: { project?: string; updated?: string; eventCount?: number; unknownProjectLabel?: string; eventsLabel?: string }): React.JSX.Element {
  return <div className="asv-matrix-meta"><span>{project ?? unknownProjectLabel}</span>{updated ? <time>{updated}</time> : null}{eventCount !== undefined ? <span>{eventCount} {eventsLabel}</span> : null}</div>;
}

export function ConversationTurn({ role, content, ordinal }: { role: string; content: string; ordinal?: number }): React.JSX.Element {
  return <article className="asv-matrix-turn"><div className="asv-matrix-meta"><strong>{role}</strong>{ordinal !== undefined ? <span>#{ordinal}</span> : null}</div><p>{content}</p></article>;
}

export function ReasoningBlock({ children, label = 'Reasoning' }: { children: ReactNode; label?: string }): React.JSX.Element {
  return <details className="asv-matrix-disclosure"><summary>{label}</summary><div>{children}</div></details>;
}

export function ToolCallCard({ tool, callId, status = 'unknown', input, output }: { tool: string; callId?: string; status?: string; input?: string; output?: string }): React.JSX.Element {
  return <details className="asv-matrix-card"><summary><strong>{tool}</strong><span className="asv-matrix-badge">{status}</span>{callId ? <small>{callId}</small> : null}</summary>{input ? <pre>{input}</pre> : null}{output ? <pre>{output}</pre> : null}</details>;
}

export function CommandOutput({ command, output, exitCode, exitLabel = 'exit' }: { command: string; output: string; exitCode?: number; exitLabel?: string }): React.JSX.Element {
  return <section className="asv-command-output"><header><code>{command}</code>{exitCode !== undefined ? <span className={exitCode === 0 ? 'is-success' : 'is-error'}>{exitLabel} {exitCode}</span> : null}</header><pre>{output}</pre></section>;
}

export function AgentBadge({ name, kind = 'agent' }: { name: string; kind?: string }): React.JSX.Element { return <span className="asv-matrix-badge" title={kind}>{name}</span>; }
export function AgentStatus({ status, label }: { status: 'idle' | 'running' | 'success' | 'error'; label?: string }): React.JSX.Element { return <span className={join('asv-matrix-status', `is-${status}`)} role="status"><span aria-hidden="true">●</span>{label ?? status}</span>; }

export function FlowNode({ label, kind, selected = false, onSelect }: { label: string; kind: string; selected?: boolean; onSelect?: () => void }): React.JSX.Element { return <button type="button" className={join('asv-flow-node', selected && 'is-selected')} onClick={onSelect}><span>{kind}</span><strong>{label}</strong></button>; }
export function FlowEdge({ label, direction = 'forward' }: { label?: string; direction?: 'forward' | 'back' }): React.JSX.Element { return <div className={join('asv-flow-edge', `is-${direction}`)} aria-label={label}>{label ? <span>{label}</span> : null}<i aria-hidden="true" /></div>; }
export function SwimlaneTrack({ actor, children, count }: { actor: string; children: ReactNode; count?: number }): React.JSX.Element { return <section className="asv-swimlane-track"><header><strong>{actor}</strong>{count !== undefined ? <span>{count}</span> : null}</header><div>{children}</div></section>; }
export function WaterfallBar({ label, start, duration, maxDuration = 100, status = 'neutral', onSelect }: { label: string; start: number; duration: number; maxDuration?: number; status?: string; onSelect?: () => void }): React.JSX.Element { const style = { '--asv-waterfall-start': `${Math.max(0, start / maxDuration * 100)}%`, '--asv-waterfall-width': `${Math.max(1, duration / maxDuration * 100)}%` } as CSSProperties; return <button type="button" className={join('asv-waterfall-bar', `is-${status}`)} style={style} onClick={onSelect}><span>{label}</span><i aria-hidden="true" /></button>; }

export function FileTree({ entries, onSelect }: { entries: Array<{ path: string; kind: 'file' | 'directory'; depth?: number }>; onSelect?: (path: string) => void }): React.JSX.Element { return <ul className="asv-file-tree">{entries.map((entry) => <li key={entry.path} style={{ paddingInlineStart: `calc(${entry.depth ?? 0} * var(--asv-space-4))` }}><button type="button" onClick={() => onSelect?.(entry.path)}><span aria-hidden="true">{entry.kind === 'directory' ? '▸' : '·'}</span>{entry.path}</button></li>)}</ul>; }
export function FileChangeRow({ path, change, count }: { path: string; change: 'added' | 'modified' | 'deleted' | 'renamed'; count?: number }): React.JSX.Element { return <div className="asv-matrix-row"><span className={join('asv-matrix-badge', `is-${change}`)}>{change}</span><code>{path}</code>{count !== undefined ? <span>{count}</span> : null}</div>; }
export function DiffHunk({ header, lines }: { header: string; lines: string[] }): React.JSX.Element { return <section className="asv-diff-hunk"><header>{header}</header><pre>{lines.join('\n')}</pre></section>; }

export function SearchFacet({ label, count, active = false, onSelect }: { label: string; count?: number; active?: boolean; onSelect?: () => void }): React.JSX.Element { return <button type="button" className={join('asv-filter-chip', active && 'is-active')} aria-pressed={active} onClick={onSelect}>{label}{count !== undefined ? <span>{count}</span> : null}</button>; }
export function FilterChip({ label, removeLabel, onRemove }: { label: string; removeLabel?: string; onRemove?: () => void }): React.JSX.Element { return <span className="asv-filter-chip is-static">{label}{onRemove ? <button type="button" aria-label={removeLabel ?? `Remove ${label}`} onClick={onRemove}>×</button> : null}</span>; }

export function EmptyState({ title, description, action }: { title: string; description?: string; action?: ReactNode }): React.JSX.Element { return <section className="asv-state asv-empty-state"><strong>{title}</strong>{description ? <p>{description}</p> : null}{action}</section>; }
export function LoadingState({ label = 'Loading' }: { label?: string }): React.JSX.Element { return <div className="asv-state asv-loading-state" role="status"><span className="asv-spinner" aria-hidden="true" />{label}</div>; }
export function ErrorState({ title = 'Unable to load', description, retryLabel = 'Retry', onRetry }: { title?: string; description?: string; retryLabel?: string; onRetry?: () => void }): React.JSX.Element { return <section className="asv-state asv-error-state" role="alert"><strong>{title}</strong>{description ? <p>{description}</p> : null}{onRetry ? <button type="button" onClick={onRetry}>{retryLabel}</button> : null}</section>; }
export function ReadOnlyBadge({ label = 'Read-only' }: { label?: string }): React.JSX.Element { return <span className="asv-matrix-badge is-readonly">{label}</span>; }
export function SourceHealthBadge({ state, detail, label }: { state: 'healthy' | 'partial' | 'error' | 'unknown'; detail?: string; label?: string }): React.JSX.Element { return <span className={join('asv-matrix-status', `is-${state}`)} title={detail}>{label ?? state}</span>; }
export function ScanProgress({ value, label }: { value: number; label?: string }): React.JSX.Element { return <label className="asv-scan-progress">{label ? <span>{label}</span> : null}<progress max={100} value={Math.max(0, Math.min(100, value))}>{value}%</progress><small>{Math.round(value)}%</small></label>; }
export function DiagnosticMetric({ label, value, hint }: { label: string; value: string | number; hint?: string }): React.JSX.Element { return <div className="asv-diagnostic-metric"><span>{label}</span><strong>{value}</strong>{hint ? <small>{hint}</small> : null}</div>; }
export function SettingsRow({ label, description, control }: { label: string; description?: string; control: ReactNode }): React.JSX.Element { return <div className="asv-settings-row"><div><strong>{label}</strong>{description ? <p>{description}</p> : null}</div><div>{control}</div></div>; }

function BooleanToggle({ label, value, onLabel = 'On', offLabel = 'Off', onChange }: { label: string; value: boolean; onLabel?: string; offLabel?: string; onChange?: ((value: boolean) => void) | undefined }): React.JSX.Element { return <button type="button" className={join('asv-matrix-toggle', value && 'is-on')} aria-pressed={value} onClick={() => onChange?.(!value)}>{label}: {value ? onLabel : offLabel}</button>; }
export function ThemeToggle({ dark, label = 'Dark theme', onLabel, offLabel, onChange }: { dark: boolean; label?: string; onLabel?: string; offLabel?: string; onChange?: (dark: boolean) => void }): React.JSX.Element { return <BooleanToggle label={label} value={dark} {...(onLabel !== undefined ? { onLabel } : {})} {...(offLabel !== undefined ? { offLabel } : {})} onChange={onChange} />; }
export function LanguageToggle({ chinese, label = '简体中文', onLabel, offLabel, onChange }: { chinese: boolean; label?: string; onLabel?: string; offLabel?: string; onChange?: (chinese: boolean) => void }): React.JSX.Element { return <BooleanToggle label={label} value={chinese} {...(onLabel !== undefined ? { onLabel } : {})} {...(offLabel !== undefined ? { offLabel } : {})} onChange={onChange} />; }
export function DensityToggle({ compact, label = 'Compact density', onLabel, offLabel, onChange }: { compact: boolean; label?: string; onLabel?: string; offLabel?: string; onChange?: (compact: boolean) => void }): React.JSX.Element { return <BooleanToggle label={label} value={compact} {...(onLabel !== undefined ? { onLabel } : {})} {...(offLabel !== undefined ? { offLabel } : {})} onChange={onChange} />; }
export function MotionToggle({ reduced, label = 'Reduced motion', onLabel, offLabel, onChange }: { reduced: boolean; label?: string; onLabel?: string; offLabel?: string; onChange?: (reduced: boolean) => void }): React.JSX.Element { return <BooleanToggle label={label} value={reduced} {...(onLabel !== undefined ? { onLabel } : {})} {...(offLabel !== undefined ? { offLabel } : {})} onChange={onChange} />; }
export function ShortcutHint({ shortcut }: { shortcut: string }): React.JSX.Element { return <kbd className="asv-kbd">{shortcut}</kbd>; }
export function DataFreshness({ timestamp, stale = false, staleLabel = 'Stale', updatedLabel = 'Updated' }: { timestamp?: string; stale?: boolean; staleLabel?: string; updatedLabel?: string }): React.JSX.Element { return <time className={join('asv-data-freshness', stale && 'is-stale')} dateTime={timestamp}>{stale ? staleLabel : updatedLabel}{timestamp ? ` · ${timestamp}` : ''}</time>; }
export function EventCount({ count, label = 'events' }: { count: number; label?: string }): React.JSX.Element { return <span className="asv-event-count">{count.toLocaleString()} {label}</span>; }
export function TokenUsage({ input, output, total, inputLabel = 'Input', outputLabel = 'Output', totalLabel = 'Total', unknownLabel = 'Unknown' }: { input?: number; output?: number; total?: number; inputLabel?: string; outputLabel?: string; totalLabel?: string; unknownLabel?: string }): React.JSX.Element { return <dl className="asv-token-usage"><div><dt>{inputLabel}</dt><dd>{input?.toLocaleString() ?? unknownLabel}</dd></div><div><dt>{outputLabel}</dt><dd>{output?.toLocaleString() ?? unknownLabel}</dd></div><div><dt>{totalLabel}</dt><dd>{total?.toLocaleString() ?? unknownLabel}</dd></div></dl>; }
export function ActivityHeatmap({ values, ariaLabel = 'Activity heatmap', onSelect }: { values: Array<{ date: string; count: number }>; ariaLabel?: string; onSelect?: (date: string) => void }): React.JSX.Element { return <div className="asv-activity-heatmap" aria-label={ariaLabel}>{values.map((item) => <button key={item.date} type="button" aria-label={`${item.date}: ${item.count}`} title={`${item.date}: ${item.count}`} className={`level-${Math.min(4, Math.max(0, item.count))}`} onClick={() => onSelect?.(item.date)} />)}</div>; }
export function MiniBarChart({ values, label = 'Chart' }: { values: number[]; label?: string }): React.JSX.Element { const max = Math.max(1, ...values); return <div className="asv-mini-bar-chart" role="img" aria-label={label}>{values.map((value, index) => <i key={`${index}-${value}`} style={{ height: `${value / max * 100}%` }} title={String(value)} />)}</div>; }
export function Sparkline({ values, label = 'Trend' }: { values: number[]; label?: string }): React.JSX.Element { const max = Math.max(1, ...values); const points = values.map((value, index) => `${values.length <= 1 ? 0 : index / (values.length - 1) * 100},${100 - value / max * 100}`).join(' '); return <svg className="asv-sparkline" role="img" aria-label={label} viewBox="0 0 100 100" preserveAspectRatio="none"><polyline points={points} fill="none" vectorEffect="non-scaling-stroke" /></svg>; }
export function RelativeTime({ value, dateTime }: { value: string; dateTime?: string }): React.JSX.Element { return <time className="asv-relative-time" dateTime={dateTime}>{value}</time>; }
export function RedactionNotice({ text = 'Sensitive values are redacted before export.' }: { text?: string }): React.JSX.Element { return <aside className="asv-redaction-notice" role="note">{text}</aside>; }
