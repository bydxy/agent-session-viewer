import { useCallback, useEffect, useState } from 'react';
import { applyTheme, setReducedMotion } from '@asv/ui';
import type { ThemeMode } from '@asv/ui';
import { isUiLanguage, type UiLanguage } from '../i18n';

export interface AppPreferences {
  language: UiLanguage;
  theme: ThemeMode;
  reducedMotion: boolean;
  uiScale: number;
  sidebarWidth: number;
  inspectorWidth: number;
  followTail: boolean;
}

export const APP_PREFERENCES_STORAGE_KEY = 'asv.preferences';
export const DEFAULT_APP_PREFERENCES: AppPreferences = {
  language: 'en', theme: 'system', reducedMotion: false, uiScale: 100, sidebarWidth: 280, inspectorWidth: 320, followTail: true,
};

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, Math.round(value)));
const isTheme = (value: unknown): value is ThemeMode => value === 'system' || value === 'light' || value === 'dark';
const readPreferences = (storage: Storage | undefined): AppPreferences => {
  if (!storage) return { ...DEFAULT_APP_PREFERENCES };
  try {
    const raw = storage.getItem(APP_PREFERENCES_STORAGE_KEY);
    if (!raw) return { ...DEFAULT_APP_PREFERENCES };
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== 'object' || parsed === null) return { ...DEFAULT_APP_PREFERENCES };
    const value = parsed as Record<string, unknown>;
    return {
      language: isUiLanguage(value.language) ? value.language : DEFAULT_APP_PREFERENCES.language,
      theme: isTheme(value.theme) ? value.theme : DEFAULT_APP_PREFERENCES.theme,
      reducedMotion: typeof value.reducedMotion === 'boolean' ? value.reducedMotion : DEFAULT_APP_PREFERENCES.reducedMotion,
      uiScale: typeof value.uiScale === 'number' && Number.isFinite(value.uiScale) ? clamp(value.uiScale, 80, 150) : DEFAULT_APP_PREFERENCES.uiScale,
      sidebarWidth: typeof value.sidebarWidth === 'number' && Number.isFinite(value.sidebarWidth) ? clamp(value.sidebarWidth, 220, 360) : DEFAULT_APP_PREFERENCES.sidebarWidth,
      inspectorWidth: typeof value.inspectorWidth === 'number' && Number.isFinite(value.inspectorWidth) ? clamp(value.inspectorWidth, 280, 420) : DEFAULT_APP_PREFERENCES.inspectorWidth,
      followTail: typeof value.followTail === 'boolean' ? value.followTail : DEFAULT_APP_PREFERENCES.followTail,
    };
  } catch {
    return { ...DEFAULT_APP_PREFERENCES };
  }
};

export const useAppPreferences = (storage?: Storage): {
  preferences: AppPreferences;
  updatePreferences: (patch: Partial<AppPreferences>) => void;
  setLanguage: (language: UiLanguage) => void;
  setTheme: (theme: ThemeMode) => void;
  setReducedMotionPreference: (reducedMotion: boolean) => void;
  setUiScale: (uiScale: number) => void;
  setSidebarWidth: (sidebarWidth: number) => void;
  setInspectorWidth: (inspectorWidth: number) => void;
  setFollowTail: (followTail: boolean) => void;
} => {
  const resolvedStorage = storage ?? (typeof window !== 'undefined' ? window.localStorage : undefined);
  const [preferences, setPreferences] = useState<AppPreferences>(() => readPreferences(resolvedStorage));
  const updatePreferences = useCallback((patch: Partial<AppPreferences>) => {
    setPreferences((current) => ({
      ...current,
      ...patch,
      language: patch.language && isUiLanguage(patch.language) ? patch.language : current.language,
      theme: patch.theme && isTheme(patch.theme) ? patch.theme : current.theme,
      reducedMotion: typeof patch.reducedMotion === 'boolean' ? patch.reducedMotion : current.reducedMotion,
      uiScale: typeof patch.uiScale === 'number' && Number.isFinite(patch.uiScale) ? clamp(patch.uiScale, 80, 150) : current.uiScale,
      sidebarWidth: typeof patch.sidebarWidth === 'number' && Number.isFinite(patch.sidebarWidth) ? clamp(patch.sidebarWidth, 220, 360) : current.sidebarWidth,
      inspectorWidth: typeof patch.inspectorWidth === 'number' && Number.isFinite(patch.inspectorWidth) ? clamp(patch.inspectorWidth, 280, 420) : current.inspectorWidth,
      followTail: typeof patch.followTail === 'boolean' ? patch.followTail : current.followTail,
    }));
  }, []);

  useEffect(() => {
    applyTheme(preferences.theme);
    setReducedMotion(preferences.reducedMotion);
    if (typeof document !== 'undefined') {
      document.documentElement.lang = preferences.language;
    }
    try { resolvedStorage?.setItem(APP_PREFERENCES_STORAGE_KEY, JSON.stringify(preferences)); } catch {
      // Storage can be unavailable or quota-limited. Runtime preferences still apply.
    }
  }, [preferences, resolvedStorage]);

  return {
    preferences,
    updatePreferences,
    setLanguage: (language) => updatePreferences({ language }),
    setTheme: (theme) => updatePreferences({ theme }),
    setReducedMotionPreference: (reducedMotion) => updatePreferences({ reducedMotion }),
    setUiScale: (uiScale) => updatePreferences({ uiScale }),
    setSidebarWidth: (sidebarWidth) => updatePreferences({ sidebarWidth }),
    setInspectorWidth: (inspectorWidth) => updatePreferences({ inspectorWidth }),
    setFollowTail: (followTail) => updatePreferences({ followTail }),
  };
};
