import type { SessionSummary } from '../../types';

export interface ProjectGroup {
  project_id: string;
  path_display: string;
  label: string;
  session_count: number;
  sessions: SessionSummary[];
}

export interface ProjectPreference {
  project_id: string;
  custom_name?: string;
  favorite: boolean;
  pinned: boolean;
  color?: 'neutral' | 'blue' | 'green' | 'amber' | 'red';
}

const preferenceStorageKey = 'asv.project-preferences.v1';

const unclassifiedPath = 'Unclassified';
const unclassifiedHashKey = '__asv_unclassified__';

const normalizePath = (value: string): string => {
  const normalized = value.trim().replaceAll('\\', '/').replace(/\/+/g, '/');
  if (!normalized || normalized === '.') return '';
  return normalized.replace(/\/$/, '');
};

const stableHash = (value: string): string => {
  let hash = 2_166_136_261;
  for (const character of value) hash = Math.imul(hash ^ character.codePointAt(0)!, 16_777_619);
  return (hash >>> 0).toString(16).padStart(8, '0');
};

const groupLabel = (path: string): string => {
  if (!path) return unclassifiedPath;
  const parts = path.split('/').filter(Boolean);
  return parts.at(-1) ?? path;
};

export const groupSessionsByProject = (sessions: SessionSummary[]): ProjectGroup[] => {
  const groups = new Map<string, SessionSummary[]>();
  for (const session of sessions) {
    const path = normalizePath(session.cwd_display);
    const current = groups.get(path) ?? [];
    current.push(session);
    groups.set(path, current);
  }
  return [...groups.entries()]
    .sort(([left], [right]) => left === '' ? 1 : right === '' ? -1 : left.localeCompare(right))
    .map(([path, grouped]) => ({
      project_id: `project-${stableHash(path === '' ? unclassifiedHashKey : `path:${path}`)}`,
      path_display: path || unclassifiedPath,
      label: groupLabel(path),
      session_count: grouped.length,
      sessions: grouped,
    }));
};

export const loadProjectPreferences = (): Record<string, ProjectPreference> => {
  if (typeof window === 'undefined') return {};
  try {
    const parsed: unknown = JSON.parse(window.localStorage.getItem(preferenceStorageKey) ?? '{}');
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return {};
    const result: Record<string, ProjectPreference> = {};
    for (const [projectId, value] of Object.entries(parsed)) {
      if (typeof value !== 'object' || value === null || Array.isArray(value)) continue;
      const item = value as Record<string, unknown>;
      result[projectId] = {
        project_id: projectId,
        favorite: item.favorite === true,
        pinned: item.pinned === true,
        ...(typeof item.custom_name === 'string' && item.custom_name.trim() ? { custom_name: item.custom_name.trim() } : {}),
        ...(item.color === 'blue' || item.color === 'green' || item.color === 'amber' || item.color === 'red' || item.color === 'neutral' ? { color: item.color } : {}),
      };
    }
    return result;
  } catch {
    return {};
  }
};

export const saveProjectPreferences = (preferences: Record<string, ProjectPreference>): void => {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(preferenceStorageKey, JSON.stringify(preferences));
  } catch {
    // Storage is optional. Runtime grouping remains available when it is blocked.
  }
};

export const projectDisplayLabel = (group: ProjectGroup, preferences: Record<string, ProjectPreference>): string => preferences[group.project_id]?.custom_name ?? group.label;
