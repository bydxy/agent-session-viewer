// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { AppDiagnostics, CanonicalEvent, StatsOverview } from '../types';
import type { SessionViewerClient } from '../services/client';
import { AnalyticsDashboard } from '../features/analytics';
import { SettingsPanel } from '../features/settings';
import { ExportPreviewDialog } from '../features/export';

const stats: StatsOverview = {
  total_sessions: 2,
  total_events: 12,
  total_errors: 1,
  token_input: null,
  token_output: 20,
  token_total: null,
  unknown_token_sessions: 2,
  models: [{ model: 'gpt-test', sessions: 2, token_input: null, token_output: 20, token_total: null }],
  tools: [{ tool_name: 'apply_patch', calls: 3, errors: 1 }],
};

const diagnostics: AppDiagnostics = {
  codex_home_display: '<CODEX_HOME>',
  index_db_ready: true,
  indexed_sessions: 2,
  indexed_events: 12,
  parse_errors: 0,
  unknown_events: 1,
  parser_version: 'test',
  last_error: null,
};

const event = (overrides: Partial<CanonicalEvent> = {}): CanonicalEvent => ({
  id: 'event-1', session_id: 'session-1', turn_id: null, ordinal: 1, timestamp: null,
  kind: 'tool_call', record_type: null, payload_type: 'custom_tool_call', actor: 'tool', status: 'success',
  tool_name: 'apply_patch', summary: '*** Update File: src/App.tsx',
  source: { file: 'rollout.jsonl', line: 1, byte_offset: 0 }, compatibility: 'supported', compatibility_reason: null,
  data: { input: '*** Begin Patch\n*** Update File: src/App.tsx\n*** End Patch' }, extensions: {}, raw: {}, ...overrides,
});

describe('analytics, settings, and export features', () => {
  it('renders unknown token totals and model/tool rows', () => {
    render(<AnalyticsDashboard stats={stats} activeSession={{ summary: { id: 'session-1' } as never, events: [event()], total_events: 1, offset: 0, has_more: false, subagents: [] }} />);
    expect(screen.getByText(/Unknown \(2 sessions without usage\)/)).toBeTruthy();
    expect(screen.getByText('gpt-test')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: /tool calls/i }));
    expect(screen.getByText('apply_patch')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: /file changes/i }));
    expect(screen.getByText('src/App.tsx')).toBeTruthy();
  });

  it('previews export before explicit confirmed export', async () => {
    const previewExport = vi.fn<SessionViewerClient['previewExport']>().mockResolvedValue({ session_id: 'session-1', format: 'json', redacted_count: 2, content: '{"ok":true}', warnings: ['Sensitive path redacted'] });
    const exportSession = vi.fn<SessionViewerClient['exportSession']>().mockResolvedValue(undefined);
    const client: Pick<SessionViewerClient, 'previewExport' | 'exportSession'> = { previewExport, exportSession };
    render(<ExportPreviewDialog open sessionId="session-1" client={client} onClose={vi.fn()} />);
    await waitFor(() => expect(previewExport).toHaveBeenCalledWith({ session_id: 'session-1', format: 'json', confirmed: false }));
    expect(screen.getByText(/review the redacted preview manually/i)).toBeTruthy();
    expect(exportSession).not.toHaveBeenCalled();
    const confirm = screen.getByRole('button', { name: /confirm & export/i });
    expect((confirm as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(confirm);
    await waitFor(() => expect(exportSession).toHaveBeenCalledWith({ session_id: 'session-1', format: 'json', confirmed: true }));
  });

  it('uses callbacks for language, theme, reduced motion, and UI scale without native select', () => {
    const setLanguage = vi.fn();
    const setTheme = vi.fn();
    const setReducedMotionPreference = vi.fn();
    const setUiScale = vi.fn();
    render(<SettingsPanel preferences={{ language: 'en', theme: 'system', reducedMotion: false, uiScale: 100, sidebarWidth: 260, inspectorWidth: 320, followTail: true }} diagnostics={diagnostics} setLanguage={setLanguage} setTheme={setTheme} setReducedMotionPreference={setReducedMotionPreference} setUiScale={setUiScale} />);
    expect(screen.queryByRole('combobox')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /language/i }));
    fireEvent.click(screen.getByRole('menuitem', { name: /简体中文/i }));
    fireEvent.click(screen.getByRole('button', { name: /theme/i }));
    fireEvent.click(screen.getByRole('menuitem', { name: /dark/i }));
    fireEvent.click(screen.getByRole('switch', { name: /reduced motion/i }));
    fireEvent.click(screen.getByRole('button', { name: /ui scale/i }));
    fireEvent.click(screen.getByRole('menuitem', { name: /125%/i }));
    expect(setLanguage).toHaveBeenCalledWith('zh-CN');
    expect(setTheme).toHaveBeenCalledWith('dark');
    expect(setReducedMotionPreference).toHaveBeenCalledWith(true);
    expect(setUiScale).toHaveBeenCalledWith(125);
  });
});
