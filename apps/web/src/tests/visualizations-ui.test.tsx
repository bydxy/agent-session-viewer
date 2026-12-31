import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import type { CanonicalEvent } from '../types';
import { LanguageProvider } from '../i18n';
import { ActivityView, FileChangesView, FlowGraphView, SwimlaneView, WaterfallView } from '../features/visualizations';
import { ComponentGallery } from '../features/gallery';

const makeEvent = (overrides: Partial<CanonicalEvent> = {}): CanonicalEvent => ({
  id: 'viz-e1',
  session_id: 'viz-s1',
  turn_id: 'turn-1',
  ordinal: 1,
  timestamp: '2026-12-31T01:00:00Z',
  kind: 'response_item',
  record_type: 'response_item',
  payload_type: 'function_call',
  actor: 'assistant',
  status: 'success',
  tool_name: 'apply_patch',
  summary: '*** Update File: src/main.ts\n+added',
  source: { file: 'sessions/2026/12/31/rollout.jsonl', line: 2, byte_offset: 120 },
  compatibility: 'supported',
  compatibility_reason: null,
  data: { patch: '*** Update File: src/main.ts\n+added' },
  extensions: {},
  raw: {},
  ...overrides,
});

describe('localized 2D visualizations and interactive component gallery', () => {
  it('renders localized zh-CN headings, flow edges, non-fabricated waterfall spans, and clickable activity jump', () => {
    const onSelectEvent = vi.fn();
    const events = [
      makeEvent(),
      makeEvent({ id: 'viz-e2', ordinal: 3, actor: 'tool', tool_name: 'shell', timestamp: 'not-a-date', summary: 'shell ok' }),
    ];

    render(
      <LanguageProvider language="zh-CN">
        <FlowGraphView events={events} onSelectEvent={onSelectEvent} />
        <SwimlaneView events={events} onSelectEvent={onSelectEvent} />
        <WaterfallView events={events} onSelectEvent={onSelectEvent} />
        <FileChangesView events={events} onSelectEvent={onSelectEvent} />
        <ActivityView events={events} onSelectEvent={onSelectEvent} />
      </LanguageProvider>,
    );

    expect(screen.getByRole('heading', { name: '执行流程' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '智能体泳道' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '工具耗时瀑布' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '文件变更' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: '活跃度日历' })).toBeTruthy();
    expect(screen.getByText('跳序推断')).toBeTruthy();
    expect(screen.getAllByText('仅序号')).toHaveLength(2);
    expect(screen.queryByText('0 ms')).toBeNull();
    expect(screen.getByText('仅源事实统计')).toBeTruthy();
    expect(screen.getByText('未知')).toBeTruthy();
    expect(screen.getByText(/归入“未知”分组/)).toBeTruthy();
    expect(screen.getAllByLabelText('状态 成功').length).toBeGreaterThanOrEqual(4);
    expect(screen.getAllByText('✓').length).toBeGreaterThanOrEqual(4);
    expect(screen.getAllByText('成功').length).toBeGreaterThanOrEqual(4);

    fireEvent.click(screen.getByRole('button', { name: /#1 apply_patch apply_patch/ }));
    expect(onSelectEvent).toHaveBeenCalledWith('viz-e1');

    fireEvent.click(screen.getByRole('button', { name: /跳序推断/ }));
    expect(onSelectEvent).toHaveBeenCalledWith('viz-e2');

    fireEvent.click(screen.getByRole('button', { name: /2026-12-31 · 1 条事件/ }));
    expect(onSelectEvent).toHaveBeenLastCalledWith('viz-e1');
  });

  it('supports localized zh-CN interactive tabs, data views, and matrix showcase in ComponentGallery', () => {
    render(
      <LanguageProvider language="zh-CN">
        <ComponentGallery />
      </LanguageProvider>,
    );

    expect(screen.getByRole('heading', { name: '组件画廊' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '主按钮' })).toBeTruthy();
    const selectTrigger = screen.getByRole('button', { name: '画廊兼容性选择器' });
    fireEvent.click(selectTrigger);
    fireEvent.click(screen.getByRole('menuitem', { name: '部分兼容' }));
    expect(selectTrigger.textContent).toContain('部分兼容');

    fireEvent.click(screen.getByRole('tab', { name: '数据视图' }));
    expect(screen.getByRole('heading', { name: '代码块' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Diff 对比视图' })).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: '全量组件' }));
    expect(screen.getByText('脱敏与导出提醒')).toBeTruthy();
    expect(screen.getByText('未归属会话')).toBeTruthy();
  });
});
