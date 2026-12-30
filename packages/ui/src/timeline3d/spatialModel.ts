export type EventStatus = 'neutral' | 'running' | 'success' | 'retry' | 'error';

export interface SpatialEvent {
  readonly id: string;
  readonly ordinal: number;
  readonly actor: string;
  readonly status: EventStatus;
  readonly turn_id: string | null;
  readonly summary: string;
}

export interface SpatialNode {
  readonly eventId: string;
  readonly actor: string;
  readonly status: EventStatus;
  readonly summary: string;
  readonly ordinal: number;
  readonly turnId: string | null;
  readonly lane: number;
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

const STATUS_ELEVATION: Readonly<Record<EventStatus, number>> = {
  neutral: 0,
  running: 0.65,
  success: 1.15,
  retry: 0.35,
  error: -0.8,
};

/** Projects immutable canonical events into stable spatial coordinates for the 3D view. */
export function projectCanonicalEvents<T extends SpatialEvent>(events: readonly T[]): SpatialNode[] {
  const actors: string[] = [];
  const actorSet = new Set<string>();
  const turns: string[] = [];
  const turnSet = new Set<string>();
  for (const event of events) {
    if (!actorSet.has(event.actor)) {
      actorSet.add(event.actor);
      actors.push(event.actor);
    }
    const turnKey = event.turn_id ?? `event:${event.id}`;
    if (!turnSet.has(turnKey)) {
      turnSet.add(turnKey);
      turns.push(turnKey);
    }
  }

  const firstOrdinal = events.reduce((minimum, event) => Math.min(minimum, event.ordinal), Number.POSITIVE_INFINITY);
  const ordinalOrigin = Number.isFinite(firstOrdinal) ? firstOrdinal : 0;
  const laneCenter = (actors.length - 1) / 2;

  return events.map((event) => {
    const lane = actors.indexOf(event.actor);
    const turnKey = event.turn_id ?? `event:${event.id}`;
    const turnDepth = turns.indexOf(turnKey);
    return {
      eventId: event.id,
      actor: event.actor,
      status: event.status,
      summary: event.summary,
      ordinal: event.ordinal,
      turnId: event.turn_id,
      lane,
      x: laneCenter === 0 ? 0 : (lane - laneCenter) / Math.max(1, laneCenter),
      y: STATUS_ELEVATION[event.status] + Math.max(0, turnDepth) * 0.16,
      z: (event.ordinal - ordinalOrigin) * 0.08,
    };
  });
}
