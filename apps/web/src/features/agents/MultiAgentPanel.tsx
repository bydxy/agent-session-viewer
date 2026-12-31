import type { CanonicalEvent, SubagentLink } from '../../types';
import { useI18n } from '../../i18n';
import { buildAgentHierarchy, selectCallChain } from './selectors';
import './agents.css';

export interface MultiAgentPanelProps {
  links: SubagentLink[];
  subagents?: SubagentLink[];
  events: CanonicalEvent[];
  sessionId: string;
  onSelectSession?: (subagentSessionId: string) => void;
  onJumpToEvent?: (eventId: string) => void;
  className?: string;
}

const formatDuration = (durationMs: number | null, unknownLabel: string): string =>
  durationMs === null ? unknownLabel : durationMs < 1000 ? `${durationMs} ms` : `${(durationMs / 1000).toFixed(2)} s`;

function Tree({ nodes, onSelectSession, onJumpToEvent }: { nodes: ReturnType<typeof buildAgentHierarchy>; onSelectSession: ((id: string) => void) | undefined; onJumpToEvent: ((id: string) => void) | undefined }): React.JSX.Element {
  const { t } = useI18n();
  return <ul className="asv-agent-tree">{nodes.map((node) => <li key={node.link.session_id}>
    <button type="button" className="asv-agent-link" onClick={() => onSelectSession?.(node.link.session_id)}>{node.link.title ?? node.link.session_id}<span className={`asv-agent-status is-${node.link.status}`}>{node.link.status}</span></button>
    {node.link.spawn_event_id ? <button type="button" className="asv-spawn-link" onClick={() => onJumpToEvent?.(node.link.spawn_event_id ?? '')}>{t('spawnEvent', { id: node.link.spawn_event_id })}</button> : null}
    {node.children.length > 0 ? <Tree nodes={node.children} onSelectSession={onSelectSession} onJumpToEvent={onJumpToEvent} /> : null}
  </li>)}</ul>;
}

export function MultiAgentPanel({ links, subagents, events, sessionId, onSelectSession, onJumpToEvent, className }: MultiAgentPanelProps): React.JSX.Element {
  const { t } = useI18n();
  const hierarchy = buildAgentHierarchy(subagents ?? links, sessionId);
  const callChain = selectCallChain(events);
  const unknownDuration = t('unknownDuration');
  return <section className={`asv-agent-panel${className ? ` ${className}` : ''}`}>
    <header className="asv-agent-heading"><h2>{t('multiAgentHierarchy')}</h2><span>{t('childSessionsCount', { count: hierarchy.length })}</span></header>
    {hierarchy.length > 0 ? <Tree nodes={hierarchy} onSelectSession={onSelectSession} onJumpToEvent={onJumpToEvent} /> : <p className="asv-agent-empty">{t('noLinkedSubagents')}</p>}
    <h3>{t('callChain')}</h3>
    <ol className="asv-call-chain">{callChain.map((entry) => <li key={entry.event.id} className={`asv-call-entry is-${entry.relation}`}>
      <span className="asv-call-kind">{entry.event.kind}{entry.event.tool_name ? ` · ${entry.event.tool_name}` : ''}</span>
      <span className="asv-call-status">{entry.relation}</span>
      <span className="asv-call-duration">{formatDuration(entry.durationMs, unknownDuration)}</span>
    </li>)}</ol>
  </section>;
}

export * from './selectors';
