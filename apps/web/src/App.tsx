import { useMemo, useState } from 'react';
import {
  Button,
  CodeBlock,
  Dialog,
  Input,
  List,
  Select,
  Sidebar,
  Switch,
  Tabs,
  Timeline,
  Toolbar,
} from '@asv/ui';
import './App.css';

const sessions = [
  { id: 'session-1', title: 'UI token validation', meta: 'packages/ui · 4m', status: 'success' as const },
  { id: 'session-2', title: 'Parser compatibility review', meta: 'crates/agent-core · 18m', status: 'running' as const },
  { id: 'session-3', title: 'Fixture diagnostics', meta: 'tests · 1h', status: 'error' as const },
];

const events = [
  { id: 'event-1', actor: 'user', kind: 'prompt', summary: 'Review the current session timeline and token setup.', status: 'neutral' as const, ordinal: 1 },
  { id: 'event-2', actor: 'assistant', kind: 'tool-call', toolName: 'vitest', summary: 'Component and guard tests are running in the isolated workspace.', status: 'running' as const, ordinal: 2 },
  { id: 'event-3', actor: 'tool', kind: 'result', toolName: 'npm test', summary: 'All visible checks completed with the expected local-only result.', status: 'success' as const, ordinal: 3 },
];

export function App(): React.JSX.Element {
  const [selected, setSelected] = useState('session-1');
  const [query, setQuery] = useState('');
  const [theme, setTheme] = useState<'system' | 'light' | 'dark'>('system');
  const [dialogOpen, setDialogOpen] = useState(false);
  const [tab, setTab] = useState('timeline');
  const visibleSessions = useMemo(() => sessions.filter((item) => item.title.toLowerCase().includes(query.toLowerCase())), [query]);

  return <div className="app-shell">
    <Sidebar items={visibleSessions} selectedId={selected} onSelect={setSelected} footer={<span>Local read-only source</span>} />
    <main className="app-main">
      <Toolbar className="app-toolbar"><div><strong>Agent Session Viewer</strong><span className="app-subtitle">Session workbench</span></div><div className="toolbar-actions"><Button size="sm" variant="secondary" onClick={() => setDialogOpen(true)}>Inspect</Button><Select compact value={theme} onChange={(id) => setTheme(id as 'system' | 'light' | 'dark')} items={[{ id: 'system', label: 'System' }, { id: 'light', label: 'Light' }, { id: 'dark', label: 'Dark' }]} /></div></Toolbar>
      <section className="app-content">
        <div className="session-heading"><div><span className="eyebrow">Selected session</span><h1>{sessions.find((item) => item.id === selected)?.title ?? 'Session'}</h1></div><Switch label="Follow tail" defaultChecked /></div>
        <Input aria-label="Search sessions" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search sessions" clearable onClear={() => setQuery('')} />
        <Tabs items={[{ id: 'timeline', label: 'Timeline' }, { id: 'source', label: 'Source' }]} value={tab} onChange={setTab} />
        {tab === 'timeline' ? <Timeline events={events} /> : <CodeBlock language="json" path="session.jsonl" code={'{\n  "status": "read-only",\n  "events": 3\n}'} />}
        <List items={['Source file', 'Parser status', 'Index state']} renderItem={(item) => <span>{item}</span>} />
      </section>
      <Dialog open={dialogOpen} title="Session details" onClose={() => setDialogOpen(false)} footer={<Button variant="primary" onClick={() => setDialogOpen(false)}>Close</Button>}><p>This workbench reads local session data and keeps source files unchanged.</p></Dialog>
    </main>
  </div>;
}
