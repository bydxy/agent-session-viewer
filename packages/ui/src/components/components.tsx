import React, {
  type ButtonHTMLAttributes,
  type HTMLAttributes,
  type InputHTMLAttributes,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
export type ButtonSize = 'sm' | 'md' | 'icon';
export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  loadingLabel?: string;
}

const cx = (...values: Array<string | false | null | undefined>): string => values.filter(Boolean).join(' ');

export function Icon({ name, size = 16 }: { name: string; size?: number }): React.JSX.Element {
  const paths: Record<string, ReactNode> = {
    chevron: <path d="m4 6 4 4 4-4" />,
    close: <path d="m4 4 8 8m0-8-8 8" />,
    check: <path d="m3 8 3 3 7-7" />,
    minus: <path d="M3 8h10" />,
    maximize: <rect x="3.5" y="3.5" width="9" height="9" rx="1" />,
    restore: <><rect x="3" y="5" width="7.5" height="7.5" rx="1" /><path d="M5.5 5V3.5a1 1 0 0 1 1-1H12a1 1 0 0 1 1 1V9a1 1 0 0 1-1 1h-1.5" /></>,
    search: <><circle cx="7" cy="7" r="4" /><path d="m10 10 3 3" /></>,
    copy: <><rect x="5" y="5" width="7" height="8" rx="1" /><path d="M3 10V3h7" /></>,
    more: <><circle cx="3" cy="8" r=".7" fill="currentColor" /><circle cx="8" cy="8" r=".7" fill="currentColor" /><circle cx="13" cy="8" r=".7" fill="currentColor" /></>,
    plus: <path d="M8 3v10M3 8h10" />,
    arrow: <path d="M3 8h9m-3-3 3 3-3 3" />,
  };
  return <svg className="asv-icon" width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">{paths[name] ?? paths.more}</svg>;
}

export function Button({ variant = 'secondary', size = 'md', loading = false, loadingLabel = 'Loading', children, className, disabled, ...props }: ButtonProps): React.JSX.Element {
  return <button {...props} type={props.type ?? 'button'} disabled={disabled || loading} className={cx('asv-button', `asv-button-${variant}`, `asv-button-${size}`, loading && 'is-loading', className)} aria-busy={loading || undefined}>
    {loading ? <><span className="asv-spinner" aria-hidden="true" /><span className="asv-button-label">{loadingLabel}</span></> : children}
  </button>;
}

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'prefix'> {
  error?: string;
  prefix?: ReactNode;
  suffix?: ReactNode;
  shortcut?: string;
  clearable?: boolean;
  onClear?: () => void;
}
export function Input({ error, prefix, suffix, shortcut, clearable, onClear, className, onChange, onCompositionStart, onCompositionEnd, ...props }: InputProps): React.JSX.Element {
  const composing = useRef(false);
  const errorId = useId();
  return <div className={cx('asv-input-wrap', error && 'has-error', className)}>
    <div className="asv-input-shell">
      {prefix ? <span className="asv-input-prefix">{prefix}</span> : null}
      <input {...props} className="asv-input" aria-invalid={error ? true : undefined} aria-describedby={error ? errorId : props['aria-describedby']} onCompositionStart={(event) => { composing.current = true; onCompositionStart?.(event); }} onCompositionEnd={(event) => { composing.current = false; onCompositionEnd?.(event); }} onChange={(event) => { if (!composing.current) onChange?.(event); }} />
      {clearable && props.value !== undefined && String(props.value).length > 0 ? <Button size="icon" variant="ghost" className="asv-input-clear" aria-label="Clear" onClick={onClear}><Icon name="close" size={14} /></Button> : null}
      {suffix ? <span className="asv-input-suffix">{suffix}</span> : null}
      {shortcut ? <kbd className="asv-kbd">{shortcut}</kbd> : null}
    </div>
    {error ? <div id={errorId} className="asv-input-error" role="alert">{error}</div> : null}
  </div>;
}

export interface DropdownItem { id: string; label: string; disabled?: boolean; description?: string; icon?: ReactNode; shortcut?: string; danger?: boolean; }
export interface DropdownProps extends Omit<HTMLAttributes<HTMLDivElement>, 'onSelect'> {
  items: DropdownItem[];
  value?: string | undefined;
  onSelect?: ((item: DropdownItem) => void) | undefined;
  open?: boolean;
  onClose?: () => void;
  up?: boolean;
}
export function Dropdown({ items, value, onSelect, open = true, onClose, up = false, className, ...props }: DropdownProps): React.JSX.Element | null {
  const firstEnabled = items.findIndex((item) => !item.disabled && item.id === value);
  const firstAvailable = items.findIndex((item) => !item.disabled);
  const [active, setActive] = useState(() => firstEnabled >= 0 ? firstEnabled : Math.max(0, firstAvailable));
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  useEffect(() => { if (open) refs.current[active]?.focus(); }, [active, open]);
  useEffect(() => { if (!open) return; const onDocument = (event: globalThis.MouseEvent) => { const target = event.target; if (!(target instanceof Node) || !refs.current.some((ref) => ref?.contains(target))) onClose?.(); }; document.addEventListener('mousedown', onDocument); return () => document.removeEventListener('mousedown', onDocument); }, [onClose, open]);
  if (!open) return null;
  const move = (direction: number): void => { let next = active; for (let i = 0; i < items.length; i += 1) { next = (next + direction + items.length) % items.length; if (!items[next]?.disabled) { setActive(next); return; } } };
  const moveToEdge = (fromStart: boolean): void => { const indexes = items.map((item, index) => item.disabled ? -1 : index).filter((index) => index >= 0); const target = fromStart ? indexes[0] : indexes[indexes.length - 1]; if (target !== undefined) setActive(target); };
  const choose = (item: DropdownItem): void => { if (item.disabled) return; onSelect?.(item); onClose?.(); };
  return <div {...props} className={cx('asv-dropdown', up && 'up', className)} role="menu">
    {items.map((item, index) => <button key={item.id} ref={(element) => { refs.current[index] = element; }} type="button" role="menuitem" disabled={item.disabled} className={cx('asv-dropdown-item', item.id === value && 'is-selected', item.id === items[active]?.id && 'is-active', item.danger && 'is-danger')} onClick={() => choose(item)} onKeyDown={(event) => { if (event.key === 'ArrowDown') { event.preventDefault(); move(1); } else if (event.key === 'ArrowUp') { event.preventDefault(); move(-1); } else if (event.key === 'Home') { event.preventDefault(); moveToEdge(true); } else if (event.key === 'End') { event.preventDefault(); moveToEdge(false); } else if (event.key === 'Enter') { event.preventDefault(); choose(item); } else if (event.key === 'Escape') { event.preventDefault(); onClose?.(); } }}>
      <span className="asv-dropdown-check">{item.id === value ? <Icon name="check" size={14} /> : null}</span>{item.icon ? <span className="asv-dropdown-icon">{item.icon}</span> : null}<span className="asv-dropdown-copy"><span>{item.label}</span>{item.description ? <small>{item.description}</small> : null}</span>{item.shortcut ? <kbd className="asv-kbd">{item.shortcut}</kbd> : null}
    </button>)}
  </div>;
}

export interface SelectProps { items: DropdownItem[]; value?: string; onChange?: (id: string) => void; placeholder?: string; disabled?: boolean; compact?: boolean; className?: string; 'aria-label'?: string; }
export function Select({ items, value, onChange, placeholder = 'Select', disabled = false, compact = false, className, 'aria-label': ariaLabel }: SelectProps): React.JSX.Element {
  const [open, setOpen] = useState(false); const [up, setUp] = useState(false); const trigger = useRef<HTMLButtonElement>(null); const selected = items.find((item) => item.id === value);
  useEffect(() => { if (!open || !trigger.current) return; const rect = trigger.current.getBoundingClientRect(); const below = window.innerHeight - rect.bottom; setUp(below < 360 && rect.top > below); }, [open]);
  return <div className={cx('asv-select', compact && 'is-compact', className)}>
    <button ref={trigger} type="button" className="asv-select-trigger" aria-label={ariaLabel} aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={() => setOpen((current) => !current)} onKeyDown={(event) => { if (event.key === 'Escape') { setOpen(false); trigger.current?.focus(); } }}><span>{selected?.label ?? placeholder}</span><Icon name="chevron" size={12} /></button>
    {open ? <Dropdown items={items} value={value} up={up} onSelect={(item) => { onChange?.(item.id); setOpen(false); trigger.current?.focus(); }} onClose={() => { setOpen(false); trigger.current?.focus(); }} /> : null}
  </div>;
}

export interface CheckboxProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type'> { label?: ReactNode; indeterminate?: boolean; }
export function Checkbox({ label, indeterminate = false, className, ...props }: CheckboxProps): React.JSX.Element {
  const ref = useRef<HTMLInputElement>(null); useEffect(() => { if (ref.current) ref.current.indeterminate = indeterminate; }, [indeterminate]);
  return <label className={cx('asv-checkbox', className)}><input {...props} ref={ref} type="checkbox" /><span className="asv-checkbox-box" aria-hidden="true">{indeterminate ? <Icon name="minus" size={12} /> : props.checked ? <Icon name="check" size={12} /> : null}</span>{label ? <span>{label}</span> : null}</label>;
}

export interface SwitchProps { checked?: boolean; defaultChecked?: boolean; onChange?: (checked: boolean) => void; disabled?: boolean; compact?: boolean; label?: ReactNode; className?: string; }
export function Switch({ checked, defaultChecked = false, onChange, disabled = false, compact = false, label, className }: SwitchProps): React.JSX.Element {
  const [inner, setInner] = useState(defaultChecked); const value = checked ?? inner;
  const toggle = (): void => { if (disabled) return; const next = !value; if (checked === undefined) setInner(next); onChange?.(next); };
  return <div className={cx('asv-switch-wrap', className)}>{label ? <span>{label}</span> : null}<button type="button" role="switch" aria-checked={value} aria-label={typeof label === 'string' ? label : undefined} className={cx('asv-switch', compact && 'is-compact', value && 'is-on')} disabled={disabled} onClick={toggle}><span className="asv-switch-thumb" /></button></div>;
}

export interface TabItem { id: string; label: string; disabled?: boolean; }
export function Tabs({ items, value, onChange, className }: { items: TabItem[]; value?: string; onChange?: (id: string) => void; className?: string }): React.JSX.Element {
  const [inner, setInner] = useState(items[0]?.id ?? ''); const current = value ?? inner; const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const select = (id: string): void => { if (value === undefined) setInner(id); onChange?.(id); };
  const move = (index: number, direction: number): void => { let next = index; for (let i = 0; i < items.length; i += 1) { next = (next + direction + items.length) % items.length; if (!items[next]?.disabled) { select(items[next]?.id ?? ''); refs.current[next]?.focus(); return; } } };
  const activeIndex = Math.max(0, items.findIndex((item) => item.id === current)); return <div className={cx('asv-tabs', className)} role="tablist" style={{ '--asv-tab-count': items.length } as React.CSSProperties}><span className="asv-tabs-thumb" aria-hidden="true" style={{ transform: `translateX(${activeIndex * 100}%)` }} />{items.map((item, index) => <button key={item.id} ref={(element) => { refs.current[index] = element; }} role="tab" type="button" aria-selected={item.id === current} tabIndex={item.id === current ? 0 : -1} disabled={item.disabled} className={cx('asv-tab', item.id === current && 'is-active')} onClick={() => select(item.id)} onKeyDown={(event) => { if (event.key === 'ArrowRight') { event.preventDefault(); move(index, 1); } else if (event.key === 'ArrowLeft') { event.preventDefault(); move(index, -1); } }}>{item.label}</button>)}</div>;
}

export interface SidebarItem { id: string; title: string; meta?: string; status?: 'neutral' | 'running' | 'success' | 'warning' | 'error'; }
export function Sidebar({ items, selectedId, onSelect, collapsed = false, onToggle, width = 260, onWidthChange, footer, title, className }: { items: SidebarItem[]; selectedId?: string; onSelect?: (id: string) => void; collapsed?: boolean; onToggle?: () => void; width?: number; onWidthChange?: (width: number) => void; footer?: ReactNode; title?: ReactNode; className?: string }): React.JSX.Element {
  const start = useRef<{ x: number; width: number } | null>(null);
  useEffect(() => { const move = (event: PointerEvent) => { if (!start.current) return; const next = Math.min(360, Math.max(220, start.current.width + event.clientX - start.current.x)); onWidthChange?.(next); }; const up = () => { start.current = null; }; window.addEventListener('pointermove', move); window.addEventListener('pointerup', up); return () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); }; }, [onWidthChange]);
  return <aside className={cx('asv-sidebar', collapsed && 'is-collapsed', className)} style={{ width: collapsed ? undefined : `${width}px` }}><div className="asv-sidebar-head">{!collapsed && title ? <span className="asv-sidebar-head-title">{title}</span> : null}<Button size="icon" variant="ghost" aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} onClick={onToggle}><Icon name="chevron" size={14} /></Button></div>{!collapsed ? <><nav className="asv-sidebar-list" aria-label="Sessions">{items.map((item) => <button key={item.id} type="button" className={cx('asv-sidebar-item', item.id === selectedId && 'is-selected')} onClick={() => onSelect?.(item.id)}><span className={cx('asv-status-dot', `is-${item.status ?? 'neutral'}`)} aria-hidden="true">{item.status === 'error' ? '×' : ''}</span><span className="asv-sidebar-copy"><strong>{item.title}</strong>{item.meta ? <small>{item.meta}</small> : null}</span></button>)}</nav>{footer ? <div className="asv-sidebar-foot">{footer}</div> : null}<span className="asv-sidebar-resizer" role="separator" aria-orientation="vertical" onPointerDown={(event) => { start.current = { x: event.clientX, width }; (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId); }} /></> : null}</aside>;
}

export function Toolbar({ children, sticky = false, className, ...props }: HTMLAttributes<HTMLElement> & { sticky?: boolean }): React.JSX.Element { return <header {...props} className={cx('asv-toolbar', sticky && 'is-sticky', className)}>{children}</header>; }

export interface ListProps<T> extends HTMLAttributes<HTMLDivElement> { items: T[]; renderItem: (item: T, index: number) => ReactNode; getKey?: (item: T, index: number) => string; empty?: ReactNode; }
export function List<T>({ items, renderItem, getKey, empty = 'No items', className, ...props }: ListProps<T>): React.JSX.Element { return <div {...props} className={cx('asv-list', className)}>{items.length === 0 ? <div className="asv-list-empty">{empty}</div> : items.map((item, index) => <div className="asv-list-row" key={getKey?.(item, index) ?? String(index)}>{renderItem(item, index)}</div>)}</div>; }

export interface TableColumn<T> { key: string; header: ReactNode; render?: (item: T) => ReactNode; numeric?: boolean; sortable?: boolean; }
export function Table<T>({ columns, rows, getKey, sortKey, sortDirection = 'asc', onSort, className }: { columns: TableColumn<T>[]; rows: T[]; getKey?: (row: T, index: number) => string; sortKey?: string; sortDirection?: 'asc' | 'desc'; onSort?: (key: string) => void; className?: string }): React.JSX.Element { return <div className={cx('asv-table-wrap', className)}><table className="asv-table"><thead><tr>{columns.map((column) => <th key={column.key} className={column.numeric ? 'is-numeric' : undefined} aria-sort={sortKey === column.key ? sortDirection === 'asc' ? 'ascending' : 'descending' : undefined}>{column.sortable ? <button type="button" className="asv-table-sort" onClick={() => onSort?.(column.key)}>{column.header}<span aria-hidden="true">{sortKey === column.key ? (sortDirection === 'asc' ? '↑' : '↓') : '↕'}</span></button> : column.header}</th>)}</tr></thead><tbody>{rows.map((row, index) => <tr key={getKey?.(row, index) ?? String(index)}>{columns.map((column) => <td key={column.key} className={column.numeric ? 'is-numeric' : undefined}>{column.render ? column.render(row) : String((row as Record<string, unknown>)[column.key] ?? '')}</td>)}</tr>)}</tbody></table></div>; }

export interface DialogProps { open: boolean; title: ReactNode; children: ReactNode; onClose: () => void; footer?: ReactNode; className?: string; }
export function Dialog({ open, title, children, onClose, footer, className }: DialogProps): React.JSX.Element | null {
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null); const trigger = useRef<HTMLElement | null>(null);
  useEffect(() => { if (!open) return; trigger.current = document.activeElement instanceof HTMLElement ? document.activeElement : null; dialogRef.current?.focus(); const onKey = (event: globalThis.KeyboardEvent) => { if (event.key === 'Escape') { event.preventDefault(); onClose(); return; } if (event.key !== 'Tab' || !dialogRef.current) return; const focusable = Array.from(dialogRef.current.querySelectorAll<HTMLElement>('button:not([disabled]),input:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])')); if (!focusable.length) return; const first = focusable[0]; const last = focusable[focusable.length - 1]; if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); } else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); } }; document.addEventListener('keydown', onKey); return () => { document.removeEventListener('keydown', onKey); trigger.current?.focus(); }; }, [onClose, open]);
  if (!open) return null;
  return <div className="asv-dialog-scrim" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}><div ref={dialogRef} className={cx('asv-dialog', className)} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}><div className="asv-dialog-head"><h2 id={titleId}>{title}</h2><Button size="icon" variant="ghost" aria-label="Close" onClick={onClose}><Icon name="close" size={16} /></Button></div><div className="asv-dialog-body">{children}</div>{footer ? <div className="asv-dialog-foot">{footer}</div> : null}</div></div>;
}

export function Drawer({ open, side = 'right', title, children, onClose, docked = false, className }: { open: boolean; side?: 'left' | 'right'; title?: ReactNode; children: ReactNode; onClose?: () => void; docked?: boolean; className?: string }): React.JSX.Element | null { if (!open) return null; return <div className={cx('asv-drawer-shell', docked && 'is-docked')}><div className={cx('asv-drawer', `is-${side}`, className)} role="complementary"><div className="asv-drawer-head">{title ? <h2>{title}</h2> : null}{onClose ? <Button size="icon" variant="ghost" aria-label="Close" onClick={onClose}><Icon name="close" size={16} /></Button> : null}</div><div className="asv-drawer-body">{children}</div></div>{!docked && onClose ? <button type="button" className="asv-drawer-scrim" aria-label="Close panel" onClick={onClose} /> : null}</div>; }

export function Tooltip({ content, children, className }: { content: ReactNode; children: React.ReactElement<{ 'aria-describedby'?: string }>; className?: string }): React.JSX.Element { const [visible, setVisible] = useState(false); const timer = useRef<number | undefined>(undefined); const show = (): void => { window.clearTimeout(timer.current); timer.current = window.setTimeout(() => setVisible(true), 350); }; const hide = (): void => { window.clearTimeout(timer.current); setVisible(false); }; useEffect(() => () => window.clearTimeout(timer.current), []); const describedChild = visible ? React.cloneElement(children, { 'aria-describedby': 'asv-tooltip' }) : children; return <span className={cx('asv-tooltip-wrap', className)} onMouseEnter={show} onMouseLeave={hide} onFocus={() => setVisible(true)} onBlur={hide}>{describedChild}{visible ? <span id="asv-tooltip" role="tooltip" className="asv-tooltip">{content}</span> : null}</span>; }

export interface ToastProps { message: ReactNode; kind?: 'info' | 'success' | 'warning' | 'error'; action?: ReactNode; onClose?: () => void; duration?: number; }
export function Toast({ message, kind = 'info', action, onClose, duration = 2600 }: ToastProps): React.JSX.Element | null { const [visible, setVisible] = useState(true); useEffect(() => { if (kind === 'error' || kind === 'warning') return; const timer = window.setTimeout(() => { setVisible(false); onClose?.(); }, duration); return () => window.clearTimeout(timer); }, [duration, kind, onClose]); if (!visible) return null; return <div className={cx('asv-toast', `is-${kind}`)} role={kind === 'error' || kind === 'warning' ? 'alert' : 'status'}>{message}{action ? <span className="asv-toast-action">{action}</span> : null}{(kind === 'error' || kind === 'warning' || onClose) ? <Button size="icon" variant="ghost" aria-label="Close" onClick={() => { setVisible(false); onClose?.(); }}><Icon name="close" size={14} /></Button> : null}</div>; }

export interface TimelineEvent { id: string; actor: string; kind: string; summary: string; status?: 'neutral' | 'running' | 'success' | 'retry' | 'error'; timestamp?: string; ordinal?: number; toolName?: string; source?: { file: string; line: number; byte_offset: number }; }
export function Timeline({ events, onSelect, selectedId, renderExpanded }: { events: TimelineEvent[]; onSelect?: (event: TimelineEvent) => void; selectedId?: string; renderExpanded?: (event: TimelineEvent) => ReactNode }): React.JSX.Element { const [expanded, setExpanded] = useState<Record<string, boolean>>({}); return <div className="asv-timeline" role="list">{events.map((event) => <article key={event.id} className={cx('asv-timeline-event', selectedId === event.id && 'is-selected')} role="listitem" onClick={() => onSelect?.(event)}><div className={cx('asv-timeline-dot', `is-${event.status ?? 'neutral'}`)} aria-hidden="true">{event.status === 'error' ? '×' : ''}</div><div className="asv-timeline-card"><div className="asv-timeline-meta"><span className="asv-badge">{event.actor}</span><span className="asv-badge">{event.toolName ?? event.kind}</span><time>{event.timestamp ?? (event.ordinal !== undefined ? `#${event.ordinal}` : '')}</time></div><p>{event.summary}</p>{event.source ? <small className="asv-source">{event.source.file}:{event.source.line} · {event.source.byte_offset}</small> : null}{renderExpanded ? <Button size="sm" variant="ghost" onClick={(click) => { click.stopPropagation(); setExpanded((state) => ({ ...state, [event.id]: !state[event.id] })); }}>{expanded[event.id] ? 'Collapse' : 'Expand'}</Button> : null}{expanded[event.id] && renderExpanded ? <div className="asv-timeline-expanded">{renderExpanded(event)}</div> : null}</div></article>)}</div>; }

export function CodeBlock({ code, language, path, className }: { code: string; language?: string; path?: string; className?: string }): React.JSX.Element { const [wrap, setWrap] = useState(false); const [copied, setCopied] = useState(false); const [limit, setLimit] = useState(20000); const text = code.slice(0, limit); const remaining = Math.max(0, code.length - text.length); const copy = async (): Promise<void> => { try { await navigator.clipboard.writeText(code); setCopied(true); window.setTimeout(() => setCopied(false), 1500); } catch { setCopied(false); } }; return <div className={cx('asv-code-block', className)}><div className="asv-code-head"><span>{language ?? 'text'}{path ? ` · ${path}` : ''}</span><span className="asv-code-actions"><Button size="sm" variant="ghost" onClick={() => setWrap((value) => !value)}>{wrap ? 'No wrap' : 'Wrap'}</Button><Button size="sm" variant="ghost" onClick={() => { void copy(); }}>{copied ? 'Copied ✓' : 'Copy'}</Button></span></div><pre className={cx(wrap && 'is-wrap')}><code>{text}</code></pre>{remaining > 0 ? <Button size="sm" variant="ghost" className="asv-code-more" onClick={() => setLimit((value) => Math.min(code.length, value + 20000))}>Show next {Math.min(20000, remaining)} characters</Button> : null}</div>; }

export interface DiffLine { type: 'context' | 'add' | 'del'; oldLine?: number; newLine?: number; text: string; }
export function DiffViewer({ lines, className }: { lines: DiffLine[]; className?: string }): React.JSX.Element { const [mode, setMode] = useState<'unified' | 'split'>('unified'); return <div className={cx('asv-diff', className)}><div className="asv-diff-head"><span>Diff</span><Tabs items={[{ id: 'unified', label: 'Unified' }, { id: 'split', label: 'Split' }]} value={mode} onChange={(id) => setMode(id as 'unified' | 'split')} /></div><div className={cx('asv-diff-lines', `is-${mode}`)}>{lines.map((line, index) => <div key={`${index}-${line.type}-${line.text}`} className={cx('asv-diff-line', `is-${line.type}`)}><span className="asv-diff-number">{line.oldLine ?? ''}</span><span className="asv-diff-number">{line.newLine ?? ''}</span><span className="asv-diff-sign">{line.type === 'add' ? '+' : line.type === 'del' ? '-' : ' '}</span><code>{line.text}</code></div>)}</div></div>; }

export interface ContextMenuItem { id: string; label: string; shortcut?: string; icon?: ReactNode; disabled?: boolean; danger?: boolean; }
export function ContextMenu({ open, x, y, items, onSelect, onClose }: { open: boolean; x: number; y: number; items: ContextMenuItem[]; onSelect?: (item: ContextMenuItem) => void; onClose?: () => void }): React.JSX.Element | null { const ref = useRef<HTMLDivElement>(null); const [active, setActive] = useState(0); useEffect(() => { if (!open) return; const move = (direction: number): void => { if (items.length === 0) return; let next = active; for (let i = 0; i < items.length; i += 1) { next = (next + direction + items.length) % items.length; if (!items[next]?.disabled) { setActive(next); return; } } }; const onKey = (event: globalThis.KeyboardEvent) => { if (event.key === 'Escape') onClose?.(); else if (event.key === 'ArrowDown') { event.preventDefault(); move(1); } else if (event.key === 'ArrowUp') { event.preventDefault(); move(-1); } else if (event.key === 'Home') { event.preventDefault(); setActive(0); } else if (event.key === 'End') { event.preventDefault(); setActive(Math.max(0, items.length - 1)); } else if (event.key === 'Enter') { const item = items[active]; if (item && !item.disabled) { onSelect?.(item); onClose?.(); } } }; document.addEventListener('keydown', onKey); ref.current?.focus(); return () => document.removeEventListener('keydown', onKey); }, [active, items, onClose, onSelect, open]); if (!open) return null; return <div ref={ref} className="asv-context-menu" role="menu" tabIndex={-1} style={{ left: `${Math.min(Math.max(8, x), Math.max(8, window.innerWidth - 248))}px`, top: `${Math.min(Math.max(8, y), Math.max(8, window.innerHeight - Math.min(360, items.length * 30 + 8) - 8))}px` }}>{items.map((item, index) => <button key={item.id} type="button" role="menuitem" disabled={item.disabled} className={cx(index === active && 'is-active', item.danger && 'is-danger')} onMouseEnter={() => setActive(index)} onClick={() => { onSelect?.(item); onClose?.(); }}>{item.icon ? <span>{item.icon}</span> : <span className="asv-context-icon" />}{item.label}{item.shortcut ? <kbd className="asv-kbd">{item.shortcut}</kbd> : null}</button>)}</div>; }
