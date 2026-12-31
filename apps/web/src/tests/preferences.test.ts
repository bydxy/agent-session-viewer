// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { DEFAULT_APP_PREFERENCES, useAppPreferences } from '../hooks/useAppPreferences';

describe('app preferences', () => {
  it('clamps persisted layout and scale values to supported ranges', () => {
    localStorage.setItem('asv.preferences', JSON.stringify({ ...DEFAULT_APP_PREFERENCES, sidebarWidth: 999, inspectorWidth: 1, uiScale: 1 }));
    const { result } = renderHook(() => useAppPreferences());
    expect(result.current.preferences.sidebarWidth).toBe(360);
    expect(result.current.preferences.inspectorWidth).toBe(280);
    expect(result.current.preferences.uiScale).toBe(80);
    act(() => result.current.setSidebarWidth(1));
    act(() => result.current.setInspectorWidth(999));
    act(() => result.current.setUiScale(999));
    expect(result.current.preferences.sidebarWidth).toBe(220);
    expect(result.current.preferences.inspectorWidth).toBe(420);
    expect(result.current.preferences.uiScale).toBe(150);
    expect(result.current.preferences.language).toBe('en');
    act(() => result.current.setLanguage('zh-CN'));
    expect(result.current.preferences.language).toBe('zh-CN');
    expect(document.documentElement.lang).toBe('zh-CN');
  });
});
