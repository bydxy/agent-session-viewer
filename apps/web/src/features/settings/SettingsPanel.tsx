import { useEffect, useState } from 'react';
import { Button, Dialog, Input, Select, Switch, Tabs } from '@asv/ui';
import type { ThemeMode } from '@asv/ui';
import type { AppDiagnostics } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import type { AppPreferences } from '../../hooks/useAppPreferences';
import './settings.css';

export interface SettingsPanelProps {
  preferences: AppPreferences;
  diagnostics?: AppDiagnostics | null;
  codexHomeDisplay?: string | null;
  client?: Pick<SessionViewerClient, 'selectCodexHome' | 'rebuildIndex'>;
  selectCodexHome?: () => Promise<string | null> | string | null | void;
  rebuildIndex?: () => Promise<void> | void;
  setTheme?: (theme: ThemeMode) => void;
  setReducedMotionPreference?: (enabled: boolean) => void;
  setUiScale?: (scale: number) => void;
  setFollowTail?: (enabled: boolean) => void;
  onSelectCodexHome?: () => Promise<string | null> | string | null | void;
  onRebuildIndex?: () => Promise<void> | void;
}

const themeItems = [{ id: 'system', label: 'System' }, { id: 'light', label: 'Light' }, { id: 'dark', label: 'Dark' }];
const scaleItems = [80, 90, 100, 110, 125, 150].map((scale) => ({ id: String(scale), label: `${scale}%` }));

const diagnosticValue = (value: string | number | boolean | null): string => value === null ? '—' : String(value);

export function SettingsPanel({ preferences, diagnostics, codexHomeDisplay, client, selectCodexHome, rebuildIndex, setTheme, setReducedMotionPreference, setUiScale, setFollowTail, onSelectCodexHome, onRebuildIndex }: SettingsPanelProps): React.JSX.Element {
  const [tab, setTab] = useState('general');
  const [busy, setBusy] = useState<'directory' | 'index' | null>(null);
  const [selectedHome, setSelectedHome] = useState<string | null>(codexHomeDisplay ?? diagnostics?.codex_home_display ?? null);
  const home = selectedHome;
  useEffect(() => { setSelectedHome(codexHomeDisplay ?? diagnostics?.codex_home_display ?? null); }, [codexHomeDisplay, diagnostics?.codex_home_display]);
  const selectDirectory = async (): Promise<void> => {
    setBusy('directory');
    try { const selected = onSelectCodexHome ? await onSelectCodexHome() : selectCodexHome ? await selectCodexHome() : await client?.selectCodexHome(); if (typeof selected === 'string' && selected.length > 0) setSelectedHome(selected); } finally { setBusy(null); }
  };
  const rebuild = async (): Promise<void> => {
    setBusy('index');
    try { if (onRebuildIndex) await onRebuildIndex(); else if (rebuildIndex) await rebuildIndex(); else await client?.rebuildIndex(); } finally { setBusy(null); }
  };
  return <section className="asv-settings" aria-label="Settings panel">
    <Tabs items={[{ id: 'general', label: 'General' }, { id: 'diagnostics', label: 'Diagnostics' }]} value={tab} onChange={setTab} />
    {tab === 'general' ? <div className="asv-settings-content">
      <div className="asv-settings-field"><span>Theme</span><Select aria-label="Theme" items={themeItems} value={preferences.theme} onChange={(value) => setTheme?.(value as ThemeMode)} /></div>
      <div className="asv-settings-field"><span>UI scale</span><Select aria-label="UI scale" items={scaleItems} value={String(preferences.uiScale)} onChange={(value) => setUiScale?.(Number(value))} /></div>
      <div className="asv-settings-row"><Switch label="Reduced motion" checked={preferences.reducedMotion} onChange={(value) => setReducedMotionPreference?.(value)} /><small>Shorten transitions and disable nonessential motion.</small></div>
      <div className="asv-settings-row"><Switch label="Follow tail by default" checked={preferences.followTail} onChange={(value) => setFollowTail?.(value)} /><small>Keep the timeline at the newest event while reading live updates.</small></div>
      <div className="asv-settings-group"><h3>Codex directory</h3><div className="asv-settings-directory"><Input aria-label="CODEX_HOME directory" value={home ?? 'Not selected'} readOnly /><Button onClick={() => { void selectDirectory(); }} loading={busy === 'directory'}>Change Directory</Button></div><p className="asv-settings-help">The source directory is read-only. Session data is indexed locally.</p><Button variant="secondary" onClick={() => { void rebuild(); }} loading={busy === 'index'}>Rebuild Index</Button></div>
    </div> : <DiagnosticsCard diagnostics={diagnostics} />}
  </section>;
}

function DiagnosticsCard({ diagnostics }: { diagnostics?: AppDiagnostics | null | undefined }): React.JSX.Element {
  if (!diagnostics) return <div className="asv-diagnostics-empty">Diagnostics are unavailable.</div>;
  const rows: Array<[string, string | number | boolean | null]> = [
    ['Index database ready', diagnostics.index_db_ready ? 'Yes' : 'No'], ['Indexed sessions', diagnostics.indexed_sessions], ['Indexed events', diagnostics.indexed_events],
    ['Parse errors', diagnostics.parse_errors], ['Unknown events', diagnostics.unknown_events], ['Parser version', diagnostics.parser_version], ['Last error', diagnostics.last_error],
  ];
  return <div className="asv-diagnostics"><div className="asv-settings-group"><h3>Diagnostics</h3><dl>{rows.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{diagnosticValue(value)}</dd></div>)}</dl></div></div>;
}

export interface SettingsDialogProps extends SettingsPanelProps { open: boolean; onClose: () => void; }

export function SettingsDialog({ open, onClose, ...props }: SettingsDialogProps): React.JSX.Element | null {
  return <Dialog open={open} title="Settings" onClose={onClose} className="asv-settings-dialog"><SettingsPanel {...props} /></Dialog>;
}
