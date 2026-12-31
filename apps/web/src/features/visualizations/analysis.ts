import type { CanonicalEvent } from '../../types';

export interface FlowNode {
  id: string;
  label: string;
  kind: string;
  status: CanonicalEvent['status'];
  ordinal: number;
  eventId: string;
}

export interface FlowEdge {
  from: string;
  to: string;
  inferred: boolean;
}

export interface SwimlaneItem {
  id: string;
  actor: string;
  label: string;
  ordinal: number;
  status: CanonicalEvent['status'];
  eventId: string;
}

export interface WaterfallItem {
  id: string;
  label: string;
  ordinal: number;
  start: number | null;
  end: number | null;
  status: CanonicalEvent['status'];
  eventId: string;
  callId: string | null;
}

export interface FileChangeItem {
  path: string;
  additions: number;
  deletions: number;
  events: number;
  lastOrdinal: number;
}

export interface ActivityPoint {
  date: string;
  count: number;
  errors: number;
  tools: number;
  firstEventId: string;
}

const asObject = (value: unknown): Record<string, unknown> | null => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return null;
  return value as Record<string, unknown>;
};

const readString = (value: unknown): string | null => typeof value === 'string' && value.trim() ? value.trim() : null;

const eventLabel = (event: CanonicalEvent): string => {
  const tool = event.tool_name ?? event.payload_type ?? event.kind;
  return `${tool} · ${event.summary.slice(0, 72)}`;
};

export const deriveFlow = (events: readonly CanonicalEvent[]): { nodes: FlowNode[]; edges: FlowEdge[] } => {
  const nodes = events.map((event) => ({
    id: event.id,
    label: eventLabel(event),
    kind: event.tool_name ?? event.payload_type ?? event.kind,
    status: event.status,
    ordinal: event.ordinal,
    eventId: event.id,
  }));
  const edges = nodes.slice(1).map((node, index) => ({
    from: nodes[index]?.id ?? '',
    to: node.id,
    inferred: nodes[index]?.ordinal !== undefined && node.ordinal - (nodes[index]?.ordinal ?? node.ordinal) > 1,
  })).filter((edge) => edge.from !== '');
  return { nodes, edges };
};

export const deriveSwimlanes = (events: readonly CanonicalEvent[]): Map<string, SwimlaneItem[]> => {
  const lanes = new Map<string, SwimlaneItem[]>();
  for (const event of events) {
    const actor = event.actor || 'unknown';
    const lane = lanes.get(actor) ?? [];
    lane.push({
      id: `${actor}-${event.id}`,
      actor,
      label: event.tool_name ?? event.payload_type ?? event.kind,
      ordinal: event.ordinal,
      status: event.status,
      eventId: event.id,
    });
    lanes.set(actor, lane);
  }
  return lanes;
};

const timestampMs = (event: CanonicalEvent): number | null => {
  if (!event.timestamp) return null;
  const parsed = Date.parse(event.timestamp);
  return Number.isFinite(parsed) ? parsed : null;
};

const callIdOf = (event: CanonicalEvent): string | null => {
  const data = asObject(event.data);
  return readString(data?.call_id) ?? readString(data?.callId) ?? readString(asObject(data?.arguments)?.call_id);
};

export const deriveWaterfall = (events: readonly CanonicalEvent[]): WaterfallItem[] => {
  const toolEvents = events.filter((event) => event.tool_name || event.kind.includes('tool') || event.payload_type?.includes('call'));
  return toolEvents.map((event, index) => {
    const start = timestampMs(event);
    const next = toolEvents[index + 1];
    const nextTimestamp = next ? timestampMs(next) : null;
    const end = event.status === 'running'
      ? null
      : start !== null && nextTimestamp !== null && nextTimestamp >= start
        ? nextTimestamp
        : null;
    return {
      id: event.id,
      label: event.tool_name ?? event.payload_type ?? event.kind,
      ordinal: event.ordinal,
      start,
      end,
      status: event.status,
      eventId: event.id,
      callId: callIdOf(event),
    };
  });
};

const normalizePath = (value: string): string => value.replaceAll('\\', '/').replace(/^\.+\//, '');

const fileNamesFromText = (text: string): string[] => {
  const matches = new Set<string>();
  const patterns = [
    /\*{3}\s+(?:Update|Add|Delete) File:\s+([^\s]+)/g,
    /(?:^|\s)(?:[ab]\/)?([\w./-]+\.(?:ts|tsx|js|jsx|rs|py|json|md|css|html|toml|yaml|yml))(?:\s|$)/g,
  ];
  for (const pattern of patterns) {
    for (const match of text.matchAll(pattern)) {
      const path = match[1];
      if (path) matches.add(normalizePath(path));
    }
  }
  return [...matches];
};

export const deriveFileChanges = (events: readonly CanonicalEvent[]): FileChangeItem[] => {
  const files = new Map<string, FileChangeItem>();
  for (const event of events) {
    const data = asObject(event.data);
    const text = [...new Set([event.summary, readString(data?.patch), readString(data?.command), readString(data?.path)].filter((value): value is string => Boolean(value)))].join('\n');
    const paths = fileNamesFromText(text);
    const additions = text.split('\n').filter((line) => line.startsWith('+') && !line.startsWith('+++')).length;
    const deletions = text.split('\n').filter((line) => line.startsWith('-') && !line.startsWith('---')).length;
    for (const path of paths) {
      const current = files.get(path) ?? { path, additions: 0, deletions: 0, events: 0, lastOrdinal: event.ordinal };
      current.additions += additions;
      current.deletions += deletions;
      current.events += 1;
      current.lastOrdinal = Math.max(current.lastOrdinal, event.ordinal);
      files.set(path, current);
    }
  }
  return [...files.values()].sort((left, right) => right.events - left.events || left.path.localeCompare(right.path));
};

export const deriveActivity = (events: readonly CanonicalEvent[]): ActivityPoint[] => {
  const points = new Map<string, ActivityPoint>();
  for (const event of events) {
    const parsedMs = timestampMs(event);
    const date = parsedMs !== null ? new Date(parsedMs).toISOString().slice(0, 10) : 'unknown';
    const point = points.get(date) ?? { date, count: 0, errors: 0, tools: 0, firstEventId: event.id };
    point.count += 1;
    if (event.status === 'error') point.errors += 1;
    if (event.tool_name || event.kind.includes('tool') || event.payload_type?.includes('call')) point.tools += 1;
    points.set(date, point);
  }
  return [...points.values()].sort((left, right) => left.date.localeCompare(right.date));
};
