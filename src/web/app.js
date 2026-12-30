const state = {
  sessions: [],
  selectedId: null,
  filter: 'all',
  query: '',
  loading: false,
  indexOnly: false,
  detailRequest: 0,
};

const POLL_MS = 4000;
const $ = (selector) => document.querySelector(selector);

function escapeHtml(value) {
  return String(value ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#039;');
}

function formatNumber(value) {
  return Number(value || 0).toLocaleString();
}

function formatDate(value, compact = false) {
  if (!value) return 'Unknown time';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);
  return new Intl.DateTimeFormat(undefined, compact
    ? { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }
    : { year: 'numeric', month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }).format(date);
}

function shortPath(value) {
  if (!value) return 'Local Codex archive';
  const clean = String(value).replaceAll('\\', '/');
  const parts = clean.split('/').filter(Boolean);
  return parts.length > 3 ? `…/${parts.slice(-3).join('/')}` : clean;
}

function statusClass(value) {
  const status = String(value || '').toLowerCase();
  if (/error|fail|cancel/.test(status)) return 'error';
  if (/run|active|progress|start/.test(status)) return 'active';
  if (/retry|recover/.test(status)) return 'retry';
  return 'success';
}

function eventIcon(event) {
  const text = `${event.kind || ''} ${event.tool || ''}`.toLowerCase();
  if (/error|fail|exception|cancel/.test(text) || event.status === 'error') return '×';
  if (/tool|command|call/.test(text) || event.tool) return '⌘';
  if (/message|user|assistant|text/.test(text)) return '◌';
  if (/retry|recover/.test(text)) return '↻';
  if (/complete|success|result|done/.test(text)) return '✓';
  return '·';
}

function visibleSessions() {
  return state.sessions.filter((session) => {
    const status = String(session.status || '').toLowerCase();
    if (state.filter === 'active' && !/run|active|progress|start/.test(status)) return false;
    if (state.filter === 'error' && !/error|fail|cancel/.test(status) && !Number(session.errors)) return false;
    if (!state.query) return true;
    return [session.title, session.cwd, session.model, session.status, session.source]
      .join(' ').toLowerCase().includes(state.query.toLowerCase());
  });
}

function renderSessionList() {
  const list = $('#session-list');
  const sessions = visibleSessions();
  $('#session-count').textContent = sessions.length;
  if (!sessions.length) {
    list.innerHTML = '<div class="empty-state compact">No matching sessions in the local archive.</div>';
    return;
  }
  list.innerHTML = sessions.map((session) => {
    const active = session.id === state.selectedId ? ' selected' : '';
    const status = statusClass(session.status);
    return `<button class="session-item${active}" data-session-id="${escapeHtml(session.id)}" type="button">
      <span class="session-status ${status}"></span>
      <span class="session-item-body"><strong>${escapeHtml(session.title || 'Untitled session')}</strong><small>${escapeHtml(shortPath(session.cwd))}</small><span class="session-item-meta"><i>${formatDate(session.updatedAt || session.startedAt, true)}</i><i>${formatNumber(session.eventCount)} events</i></span></span>
      <span class="session-chevron">›</span>
    </button>`;
  }).join('');
  list.querySelectorAll('[data-session-id]').forEach((button) => {
    button.addEventListener('click', () => selectSession(button.dataset.sessionId));
  });
}

function renderStats() {
  const sessions = state.sessions;
  const toolCalls = sessions.reduce((sum, session) => sum + Number(session.toolCalls || 0), 0);
  const errors = sessions.reduce((sum, session) => sum + Number(session.errors || 0), 0);
  const active = sessions.filter((session) => /run|active|progress|start/i.test(session.status || '')).length;
  const latest = sessions.map((session) => session.updatedAt || session.startedAt).filter(Boolean).sort().at(-1);
  $('#stat-sessions').textContent = formatNumber(sessions.length);
  $('#stat-session-note').textContent = active ? `${active} active right now` : 'Local archive indexed';
  $('#stat-tools').textContent = formatNumber(toolCalls);
  $('#stat-errors').textContent = formatNumber(errors);
  $('#stat-error-note').textContent = errors ? `${errors} signal${errors === 1 ? '' : 's'} detected` : 'No errors detected';
  $('#stat-activity').textContent = latest ? formatDate(latest, true) : '—';
  $('#stat-activity-note').textContent = latest ? 'Most recent local event' : 'Waiting for first scan';
}

function renderDetail(session) {
  if (!session) {
    $('#detail-empty').classList.remove('hidden');
    $('#detail-content').classList.add('hidden');
    return;
  }
  $('#detail-empty').classList.add('hidden');
  $('#detail-content').classList.remove('hidden');
  const status = statusClass(session.status);
  $('#detail-status-ring').className = `status-ring ${status}`;
  $('#detail-source').textContent = `${session.source || 'CODEX'} SESSION`;
  $('#detail-title').textContent = session.title || 'Untitled session';
  $('#detail-path').textContent = session.cwd || 'Local Codex archive';
  $('#detail-status').textContent = session.indexOnly ? 'INDEXING' : String(session.status || 'READY').toUpperCase();
  $('#detail-status').className = `live-tag ${status}`;
  $('#detail-date').textContent = formatDate(session.updatedAt || session.startedAt, true);
  $('#detail-events').textContent = formatNumber(session.eventCount || session.events?.length);
  $('#detail-tools').textContent = formatNumber(session.toolCalls || session.events?.filter((event) => event.tool).length);
  $('#detail-errors').textContent = formatNumber(session.errors || session.events?.filter((event) => event.status === 'error').length);
  $('#detail-model').textContent = session.model || '—';
  $('#detail-live-note').innerHTML = session.indexOnly ? '<i></i> Reading rollout events' : '<i></i> Auto-refreshing';
  renderTimeline(session.events || [], Boolean(session.indexOnly));
}

function renderTimeline(events, indexing = false) {
  const timeline = $('#timeline');
  if (!events.length) {
    timeline.innerHTML = `<div class="empty-state">${indexing ? 'The session index is ready. Reading rollout events…' : 'This session has no normalized events yet.'}</div>`;
    return;
  }
  timeline.innerHTML = events.map((event, index) => {
    const status = statusClass(event.status);
    const type = escapeHtml(event.kind || 'event').replaceAll('_', ' ');
    const summary = event.summary ? escapeHtml(event.summary) : 'No summary available';
    const extra = event.tool ? `<span class="event-tool">${escapeHtml(event.tool)}</span>` : '';
    return `<article class="timeline-event ${status}" style="--delay:${Math.min(index * 28, 420)}ms">
      <div class="timeline-rail"><span class="timeline-dot">${eventIcon(event)}</span></div>
      <div class="event-card"><div class="event-top"><div><span class="event-kind">${type}</span>${extra}</div><time>${escapeHtml(formatDate(event.timestamp, true))}</time></div><p>${summary}</p><div class="event-bottom"><span>${escapeHtml(event.actor || 'system')}</span><span>#${escapeHtml(event.ordinal ?? index)}</span><button class="raw-toggle" type="button" data-raw-index="${index}">raw ↗</button></div><pre class="raw-event hidden" data-raw-content="${index}">${escapeHtml(JSON.stringify(event.raw ?? event, null, 2))}</pre></div>
    </article>`;
  }).join('');
  timeline.querySelectorAll('.raw-toggle').forEach((button) => {
    button.addEventListener('click', () => {
      const raw = timeline.querySelector(`[data-raw-content="${button.dataset.rawIndex}"]`);
      raw?.classList.toggle('hidden');
      button.textContent = raw?.classList.contains('hidden') ? 'raw ↗' : 'hide raw ↙';
    });
  });
}

async function fetchJson(path) {
  const response = await fetch(path, { cache: 'no-store' });
  if (!response.ok) throw new Error(`Request failed (${response.status})`);
  return response.json();
}

async function loadSessions({ preserveSelection = true } = {}) {
  if (state.loading) return;
  state.loading = true;
  $('#connection-label').textContent = 'Scanning local archive';
  try {
    const result = await fetchJson(`/api/sessions?limit=1000${state.query ? `&q=${encodeURIComponent(state.query)}` : ''}`);
    state.sessions = Array.isArray(result.sessions) ? result.sessions : [];
    state.indexOnly = Boolean(result.indexOnly);
    if (!preserveSelection || !state.selectedId || !state.sessions.some((session) => session.id === state.selectedId)) {
      state.selectedId = state.sessions[0]?.id || null;
    }
    renderStats();
    renderSessionList();
    $('#connection-label').textContent = state.indexOnly ? 'Index ready · reading rollouts' : 'Live · local archive';
    if (state.selectedId) await loadDetail(state.selectedId);
    else renderDetail(null);
  } catch (error) {
    $('#connection-label').textContent = 'Reader unavailable';
    $('#session-list').innerHTML = `<div class="empty-state compact">${escapeHtml(error.message)}<br /><small>Start the local server and try again.</small></div>`;
  } finally {
    state.loading = false;
  }
}

async function loadDetail(id) {
  const requestId = ++state.detailRequest;
  try {
    const detail = await fetchJson(`/api/sessions/${encodeURIComponent(id)}`);
    if (requestId !== state.detailRequest) return;
    renderDetail(detail);
  } catch (error) {
    if (requestId !== state.detailRequest) return;
    $('#timeline').innerHTML = `<div class="empty-state">${escapeHtml(error.message)}</div>`;
  }
}

async function selectSession(id) {
  state.selectedId = id;
  renderSessionList();
  await loadDetail(id);
}

function installInteractions() {
  $('#refresh-button').addEventListener('click', () => loadSessions({ preserveSelection: true }));
  $('#session-search').addEventListener('input', (event) => {
    state.query = event.target.value.trim();
    renderSessionList();
  });
  document.querySelectorAll('.filter').forEach((button) => {
    button.addEventListener('click', () => {
      state.filter = button.dataset.filter;
      document.querySelectorAll('.filter').forEach((item) => {
        const active = item === button;
        item.classList.toggle('active', active);
        item.setAttribute('aria-pressed', String(active));
      });
      renderSessionList();
    });
  });
}

installInteractions();
loadSessions({ preserveSelection: false });
window.setInterval(() => loadSessions({ preserveSelection: true }), POLL_MS);
