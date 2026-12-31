import { describe, expect, it } from 'vitest';
import type { SessionSummary } from '../types';
import { groupSessionsByProject, loadProjectPreferences, projectDisplayLabel, saveProjectPreferences } from '../features/sessions/projectGrouping';

const session = (id: string, cwd_display: string): SessionSummary => ({
  id,
  title: id,
  cwd_display,
  model: null,
  status: 'completed',
  started_at: null,
  updated_at: null,
  event_count: 1,
  tool_calls: 0,
  errors: 0,
  token_total: null,
  token_input: null,
  token_output: null,
  source_file: `sessions/${id}.jsonl`,
  compatibility: 'supported',
});

describe('groupSessionsByProject', () => {
  it('groups sessions by normalized cwd and produces stable ids', () => {
    const groups = groupSessionsByProject([
      session('one', '<USER_HOME>\\work\\demo'),
      session('two', '<USER_HOME>/work/demo/'),
      session('three', ''),
    ]);
    expect(groups).toHaveLength(2);
    expect(groups[0]!.session_count).toBe(2);
    expect(groups[0]!.project_id).toMatch(/^project-[0-9a-f]{8}$/);
    expect(groups[0]!.path_display).toBe('<USER_HOME>/work/demo');
    expect(groups[1]!.path_display).toBe('Unclassified');
  });

  it('uses a persisted custom project name when available', () => {
    const [group] = groupSessionsByProject([session('named', '<USER_HOME>\\work\\named')]);
    expect(group).toBeDefined();
    expect(projectDisplayLabel(group!, { [group!.project_id]: { project_id: group!.project_id, custom_name: '核心项目', favorite: true, pinned: false } })).toBe('核心项目');
    expect(projectDisplayLabel(group!, {})).toBe(group!.label);
  });

  it('round-trips safe project preferences through local storage', () => {
    const preferences = { 'project-demo': { project_id: 'project-demo', custom_name: 'Demo', favorite: true, pinned: false, color: 'blue' as const } };
    saveProjectPreferences(preferences);
    expect(loadProjectPreferences()).toEqual(preferences);
    window.localStorage.clear();
  });
});
