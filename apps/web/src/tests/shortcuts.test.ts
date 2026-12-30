// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useGlobalShortcuts } from '../hooks/useGlobalShortcuts';

describe('global shortcuts', () => {
  it('dispatches Ctrl+K and Escape', () => {
    const onSearch = vi.fn();
    const onEscape = vi.fn();
    renderHook(() => useGlobalShortcuts({ onSearch, onEscape }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(onSearch).toHaveBeenCalledOnce();
    expect(onEscape).toHaveBeenCalledOnce();
  });

  it('ignores regular arrow navigation while typing', () => {
    const onMoveSelection = vi.fn();
    renderHook(() => useGlobalShortcuts({ onMoveSelection }));
    const input = document.createElement('input');
    document.body.append(input);
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    expect(onMoveSelection).not.toHaveBeenCalled();
    act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown' })));
    expect(onMoveSelection).toHaveBeenCalledWith('down');
  });
});

