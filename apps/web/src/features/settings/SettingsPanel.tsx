import { useEffect, useState } from 'react';
import { Button, Dialog, Input, Select, Switch, Tabs } from '@asv/ui';
import type { ThemeMode } from '@asv/ui';
import type { AppDiagnostics } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import type { AppPreferences } from '../../hooks/useAppPreferences';
import { useI18n, type UiLanguage } from '../../i18n';
import './settings.css';

export interface SettingsPanelProps {
  preferences: AppPreferences;
  diagnostics?: AppDiagnostics | null;
  codexHomeDisplay?: string | null;
  client?: Pick<SessionViewerClient, 'selectCodexHome' | 'rebuildIndex'>;
  selectCodexHome?: () => Promise<string | null> | string | null | void;
  rebuildIndex?: () => Promise<void> | void;
  setLanguage?: (language: UiLanguage) => void;
  setTheme?: (theme: ThemeMode) => void;
  setReducedMotionPreference?: (enabled: boolean) => void;
  setUiScale?: (scale: number) => void;
  setFollowTail?: (enabled: boolean) => void;
  onSelectCodexHome?: () => Promise<string | null> | string | null | void;
  onRebuildIndex?: () => Promise<void> | void;
}

const scaleItems = [80, 90, 100, 110, 125, 150].map((scale) => ({ id: String(scale), label: `${scale}%` }));
const diagnosticValue = (value: string | number | boolean | null): string => value === null ? '—' : String(value);

export function SettingsPanel({ preferences, diagnostics, codexHomeDisplay, client, selectCodexHome, rebuildIndex, setLanguage, setTheme, setReducedMotionPreference, setUiScale, setFollowTail, onSelectCodexHome, onRebuildIndex }: SettingsPanelProps): React.JSX.Element {
  const { t } = useI18n();
  const [tab, setTab] = useState('general');
  const [busy, setBusy] = useState<'directory' | 'index' | null>(null);
  const [selectedHome, setSelectedHome] = useState<string | null>(codexHomeDisplay ?? diagnostics?.codex_home_display ?? null);
  const home = selectedHome;
  useEffect(() => { setSelectedHome(codexHomeDisplay ?? diagnostics?.codex_home_display ?? null); }, [codexHomeDisplay, diagnostics?.codex_home_display]);

  const languageItems = [
    { id: 'en', label: t('languageEn') },
    { id: 'zh-CN', label: t('languageZhCn') },
  ];
  const themeItems = [
    { id: 'system', label: t('themeSystem') },
    { id: 'light', label: t('themeLight') },
    { id: 'dark', label: t('themeDark') },
  ];

  const selectDirectory = async (): Promise<void> => {
    setBusy('directory');
    try { const selected = onSelectCodexHome ? await onSelectCodexHome() : selectCodexHome ? await selectCodexHome() : await client?.selectCodexHome(); if (typeof selected === 'string' && selected.length > 0) setSelectedHome(selected); } finally { setBusy(null); }
  };
  const rebuild = async (): Promise<void> => {
    setBusy('index');
    try { if (onRebuildIndex) await onRebuildIndex(); else if (rebuildIndex) await rebuildIndex(); else await client?.rebuildIndex(); } finally { setBusy(null); }
  };
  return <section className="asv-settings" aria-label={t('settingsPanelAria')}>
    <Tabs items={[{ id: 'general', label: t('tabGeneral') }, { id: 'diagnostics', label: t('tabDiagnostics') }]} value={tab} onChange={setTab} />
    {tab === 'general' ? <div className="asv-settings-content">
      <div className="asv-settings-field"><span>{t('labelLanguage')}</span><Select aria-label={t('labelLanguage')} items={languageItems} value={preferences.language ?? 'en'} onChange={(value) => setLanguage?.(value as UiLanguage)} /></div>
      <div className="asv-settings-field"><span>{t('labelTheme')}</span><Select aria-label={t('labelTheme')} items={themeItems} value={preferences.theme} onChange={(value) => setTheme?.(value as ThemeMode)} /></div>
      <div className="asv-settings-field"><span>{t('labelUiScale')}</span><Select aria-label={t('labelUiScale')} items={scaleItems} value={String(preferences.uiScale)} onChange={(value) => setUiScale?.(Number(value))} /></div>
      <div className="asv-settings-row"><Switch label={t('labelReducedMotion')} checked={preferences.reducedMotion} onChange={(value) => setReducedMotionPreference?.(value)} /><small>{t('descReducedMotion')}</small></div>
      <div className="asv-settings-row"><Switch label={t('labelFollowTail')} checked={preferences.followTail} onChange={(value) => setFollowTail?.(value)} /><small>{t('descFollowTail')}</small></div>
      <div className="asv-settings-group"><h3>{t('codexDirectoryHeading')}</h3><div className="asv-settings-directory"><Input aria-label={t('codexDirectoryAria')} value={home ?? t('notSelected')} readOnly /><Button onClick={() => { void selectDirectory(); }} loading={busy === 'directory'}>{t('changeDirectory')}</Button></div><p className="asv-settings-help">{t('codexDirReadOnlyHelp')}</p><Button variant="secondary" onClick={() => { void rebuild(); }} loading={busy === 'index'}>{t('rebuildIndex')}</Button></div>
    </div> : <DiagnosticsCard diagnostics={diagnostics} />}
  </section>;
}

function DiagnosticsCard({ diagnostics }: { diagnostics?: AppDiagnostics | null | undefined }): React.JSX.Element {
  const { t } = useI18n();
  if (!diagnostics) return <div className="asv-diagnostics-empty">{t('diagnosticsUnavailable')}</div>;
  const rows: Array<[string, string | number | boolean | null]> = [
    [t('diagDbReady'), diagnostics.index_db_ready ? t('yes') : t('no')],
    [t('diagIndexedSessions'), diagnostics.indexed_sessions],
    [t('diagIndexedEvents'), diagnostics.indexed_events],
    [t('diagParseErrors'), diagnostics.parse_errors],
    [t('diagUnknownEvents'), diagnostics.unknown_events],
    [t('diagParserVersion'), diagnostics.parser_version],
    [t('diagLastError'), diagnostics.last_error],
  ];
  const source = diagnostics.source;
  if (source) {
    rows.push(
      [t('diagSourceOrigin'), source.origin],
      [t('diagRootFound'), source.root_found ? t('yes') : t('no')],
      [t('diagSessionsFound'), source.sessions_found ? t('yes') : t('no')],
      [t('diagArchivedSessionsFound'), source.archived_sessions_found ? t('yes') : t('no')],
      [t('diagSessionIndexFound'), source.session_index_found ? t('yes') : t('no')],
      [t('diagStateSqliteFound'), source.state_sqlite_found ? t('yes') : t('no')],
      [t('diagRolloutFiles'), source.rollout_files],
      [t('diagArchivedRolloutFiles'), source.archived_rollout_files],
      [t('diagWarnings'), source.warnings.length],
    );
  }
  return <div className="asv-diagnostics"><div className="asv-settings-group"><h3>{t('tabDiagnostics')}</h3><dl>{rows.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{diagnosticValue(value)}</dd></div>)}</dl></div></div>;
}

export interface SettingsDialogProps extends SettingsPanelProps { open: boolean; onClose: () => void; }

export function SettingsDialog({ open, onClose, ...props }: SettingsDialogProps): React.JSX.Element | null {
  const { t } = useI18n();
  return <Dialog open={open} title={t('settings')} onClose={onClose} className="asv-settings-dialog"><SettingsPanel {...props} /></Dialog>;
}
