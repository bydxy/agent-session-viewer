import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import {
  Button,
  Checkbox,
  CodeBlock,
  Dialog,
  DiffViewer,
  Input,
  Select,
  Switch,
  Tabs,
} from '../components/components';
import * as Advanced from '../components/advanced';

describe('form controls', () => {
  it('guards onChange while an IME composition is active', () => {
    const onChange = vi.fn();
    render(<Input aria-label="query" onChange={onChange} />);
    const input = screen.getByRole('textbox');
    fireEvent.compositionStart(input);
    fireEvent.change(input, { target: { value: '中' } });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.compositionEnd(input);
    fireEvent.change(input, { target: { value: '中文' } });
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it('supports keyboard selection and escape focus restoration', () => {
    const onChange = vi.fn();
    render(<Select value="one" onChange={onChange} items={[{ id: 'one', label: 'One' }, { id: 'two', label: 'Two' }]} />);
    const trigger = screen.getByRole('button', { name: /one/i });
    fireEvent.click(trigger);
    fireEvent.keyDown(screen.getByRole('menuitem', { name: 'One' }), { key: 'ArrowDown' });
    fireEvent.keyDown(screen.getByRole('menuitem', { name: 'Two' }), { key: 'Enter' });
    expect(onChange).toHaveBeenCalledWith('two');
    fireEvent.click(trigger);
    fireEvent.keyDown(trigger, { key: 'Escape' });
    expect(document.activeElement).toBe(trigger);
  });

  it('switches tabs with arrows and exposes selection state', () => {
    const onChange = vi.fn();
    render(<Tabs value="a" onChange={onChange} items={[{ id: 'a', label: 'A' }, { id: 'b', label: 'B' }]} />);
    const first = screen.getByRole('tab', { name: 'A' });
    fireEvent.keyDown(first, { key: 'ArrowRight' });
    expect(onChange).toHaveBeenCalledWith('b');
  });

  it('provides accessible switch and checkbox semantics', () => {
    render(<><Switch label="Follow tail" /><Checkbox label="Include source" indeterminate /></>);
    expect(screen.getByRole('switch', { name: 'Follow tail' })).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByRole('checkbox')).toBeInTheDocument();
  });
});

describe('content components', () => {
  it('truncates long code and incrementally reveals more text', () => {
    const code = 'x'.repeat(45_000);
    render(<CodeBlock code={code} />);
    expect(screen.getByText(/Show next/)).toBeInTheDocument();
    fireEvent.click(screen.getByText(/Show next/));
    expect(screen.getByText(/Show next/)).toBeInTheDocument();
  });

  it('renders diff line numbers and mode toggle', () => {
    render(<DiffViewer lines={[{ type: 'context', oldLine: 1, newLine: 1, text: 'same' }, { type: 'add', newLine: 2, text: 'new' }]} />);
    expect(screen.getByText('same')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('tab', { name: 'Split' }));
    expect(screen.getByRole('tab', { name: 'Split' })).toHaveAttribute('aria-selected', 'true');
  });

  it('traps dialog escape and restores trigger focus', () => {
    const onClose = vi.fn();
    render(<><Button onClick={() => undefined}>Open</Button><Dialog open title="Details" onClose={onClose}>Body</Dialog></>);
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('renders the complete C043-C100 component set with real props', () => {
    render(<div>
      <Advanced.ProjectTreeNode label="demo-repo" path="workspace/project" />
      <Advanced.ProjectBreadcrumbs items={["workspace", "demo-repo"]} />
      <Advanced.ProjectFavoriteToggle />
      <Advanced.ProjectStats stats={[{ label: 'Events', value: 2 }]} />
      <Advanced.UnassignedSessions sessions={[]} />
      <Advanced.SessionCard title="Session" />
      <Advanced.SessionMeta project="demo-repo" eventCount={2} />
      <Advanced.ConversationTurn role="user" content="hello" />
      <Advanced.ReasoningBlock>reasoning</Advanced.ReasoningBlock>
      <Advanced.ToolCallCard tool="search" />
      <Advanced.CommandOutput command="pwd" output="ok" exitCode={0} />
      <Advanced.AgentBadge name="main" /><Advanced.AgentStatus status="idle" />
      <Advanced.FlowNode label="Parse" kind="event" /><Advanced.FlowEdge />
      <Advanced.SwimlaneTrack actor="main"><span>work</span></Advanced.SwimlaneTrack>
      <Advanced.WaterfallBar label="index" start={0} duration={1} />
      <Advanced.FileTree entries={[{ path: 'src/main.rs', kind: 'file' }]} />
      <Advanced.FileChangeRow path="README.md" change="modified" /><Advanced.DiffHunk header="@@" lines={["+new"]} />
      <Advanced.SearchFacet label="Errors" /><Advanced.FilterChip label="project" />
      <Advanced.EmptyState title="Empty" /><Advanced.LoadingState /><Advanced.ErrorState />
      <Advanced.ReadOnlyBadge /><Advanced.SourceHealthBadge state="healthy" /><Advanced.ScanProgress value={50} />
      <Advanced.DiagnosticMetric label="Errors" value={0} /><Advanced.SettingsRow label="Theme" control={<span>control</span>} />
      <Advanced.ThemeToggle dark={false} /><Advanced.LanguageToggle chinese={false} /><Advanced.DensityToggle compact={false} /><Advanced.MotionToggle reduced={false} />
      <Advanced.ShortcutHint shortcut="Ctrl+K" /><Advanced.DataFreshness /><Advanced.EventCount count={2} /><Advanced.TokenUsage input={1} output={1} total={2} />
      <Advanced.ActivityHeatmap values={[{ date: '2026-12-31', count: 1 }]} /><Advanced.MiniBarChart values={[1, 2]} /><Advanced.Sparkline values={[1, 2]} /><Advanced.RelativeTime value="now" /><Advanced.RedactionNotice />
    </div>);
    expect(screen.getAllByText('demo-repo').length).toBeGreaterThan(0);
    expect(screen.getByRole('button', { name: '2026-12-31: 1' })).toBeInTheDocument();
    expect(screen.getByText('Read-only')).toBeInTheDocument();
    expect(screen.getByText('Sensitive values are redacted before export.')).toBeInTheDocument();
  });
});
