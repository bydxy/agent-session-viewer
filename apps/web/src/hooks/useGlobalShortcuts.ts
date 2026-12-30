import { useEffect } from 'react';

export type SelectionMove = 'up' | 'down';

export interface GlobalShortcutOptions {
  onSearch?: () => void;
  onToggleSidebar?: () => void;
  onToggleInspector?: () => void;
  onRefresh?: () => void;
  onExport?: () => void;
  onEscape?: () => void;
  onMoveSelection?: (direction: SelectionMove) => void;
}

const isTypingTarget = (target: EventTarget | null): boolean => {
  if (!(target instanceof HTMLElement)) return false;
  const tagName = target.tagName.toLowerCase();
  return tagName === 'input' || tagName === 'textarea' || target.isContentEditable;
};

export const useGlobalShortcuts = (options: GlobalShortcutOptions): void => {
  useEffect(() => {
    const handler = (event: KeyboardEvent): void => {
      const modifier = event.ctrlKey || event.metaKey;
      const typing = isTypingTarget(event.target);
      if (event.key === 'Escape') {
        event.preventDefault();
        options.onEscape?.();
        return;
      }
      if (modifier) {
        const key = event.key.toLowerCase();
        const callback = key === 'k' ? options.onSearch
          : key === 'b' ? options.onToggleSidebar
            : key === 'i' ? options.onToggleInspector
              : key === 'r' ? options.onRefresh
                : key === 'e' ? options.onExport : undefined;
        if (callback) {
          event.preventDefault();
          callback();
        }
        return;
      }
      if (typing) return;
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        options.onMoveSelection?.('up');
      } else if (event.key === 'ArrowDown') {
        event.preventDefault();
        options.onMoveSelection?.('down');
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [options]);
};
