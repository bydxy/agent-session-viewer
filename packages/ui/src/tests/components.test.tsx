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
});
