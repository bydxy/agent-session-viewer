import type { CanonicalEvent, SubagentLink } from '../../types';

export interface AgentTreeNode {
  link: SubagentLink;
  children: AgentTreeNode[];
}

export interface CallChainEntry {
  event: CanonicalEvent;
  nextEvent: CanonicalEvent | null;
  durationMs: number | null;
  relation: 'parallel' | 'retry' | 'error' | 'event';
}

export const selectLinkedSubagents = (links: SubagentLink[], parentSessionId: string): SubagentLink[] => {
  const deduped = new Map<string, SubagentLink>();
  for (const link of links) {
    if (link.parent_session_id !== parentSessionId) continue;
    const existing = deduped.get(link.session_id);
    if (!existing || (!existing.spawn_event_id && link.spawn_event_id)) {
      deduped.set(link.session_id, link);
    }
  }
  return Array.from(deduped.values());
};

export const buildAgentHierarchy = (links: SubagentLink[], rootSessionId: string): AgentTreeNode[] => {
  const build = (parentId: string, visited: ReadonlySet<string>): AgentTreeNode[] => selectLinkedSubagents(links, parentId).filter((link) => !visited.has(link.session_id)).map((link) => {
    const nextVisited = new Set(visited);
    nextVisited.add(link.session_id);
    return { link, children: build(link.session_id, nextVisited) };
  });
  return build(rootSessionId, new Set([rootSessionId]));
};

export const computeAdjacentDuration = (start: CanonicalEvent, end: CanonicalEvent | null): number | null => {
  if (!end || !start.timestamp || !end.timestamp) return null;
  const startMs = Date.parse(start.timestamp);
  const endMs = Date.parse(end.timestamp);
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs < startMs) return null;
  return endMs - startMs;
};

export const selectCallChain = (events: CanonicalEvent[]): CallChainEntry[] => events.map((event, index) => {
  const nextEvent = events[index + 1] ?? null;
  const relation = event.status === 'retry' ? 'retry' : event.status === 'error' || event.compatibility === 'parse-error' ? 'error' : event.kind.includes('parallel') ? 'parallel' : 'event';
  return { event, nextEvent, durationMs: computeAdjacentDuration(event, nextEvent), relation };
});

export const selectSubagentLinks = selectLinkedSubagents;
export const getToolDuration = computeAdjacentDuration;
export const buildCallChain = selectCallChain;
