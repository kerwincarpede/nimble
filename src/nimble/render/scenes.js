// Runs in the page after capture/backend.js. Overrides its sample data for the asked scene.
(o) => {
  const inner = window.__TAURI_INTERNALS__.invoke;
  const handlers = [];
  const emit = (event, payload) => handlers.filter((h) => h.event === event).forEach((h) => window['_' + h.handler]({ event, id: 0, payload }));
  const has = (name) => o.scene.includes(name);
  const display = o.display;
  const NAMES = ['Code', 'Design', 'Plan', 'Chat', 'Mail', 'Music', 'Browser', 'Notes', 'Photos', 'Games', 'Terminal', 'Reading', 'Finance', 'Travel'];
  const LONG = ['Client website relaunch', 'Quarterly planning and budgets', 'Übersetzungsprüfung', 'Research', 'Home'];
  const names = has('long') ? LONG : has('many') ? NAMES : NAMES.slice(0, 5);
  const rows = names.map((name, i) => ({ name, displayId: display.id, showing: i === (has('last') ? names.length - 1 : 1), windows: i === 3 ? 0 : (i % 4) + 1 }));
  if (has('displays')) rows.push({ name: 'Video', displayId: 'studio', showing: true, windows: 2 }, { name: 'Docs', displayId: 'studio', showing: false, windows: 1 });
  if (has('empty')) rows.forEach((row) => { row.windows = 0; });
  if (has('labels')) rows.forEach((row) => { row.label = row.name[0].toUpperCase(); });
  const benchRun = (extra) => ({ id: 7, sequence: 1, profileId: 'shop', profileName: 'Online shop', color: 4, glyph: 'square', mode: 'switch', state: 'running', settled: 2, total: 5, failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, currentLabel: 'Browser', currentKind: 'app', currentIcon: null, landingDesk: 'Code', detail: null, durationMs: 1200, ...extra });
  const bench = has('benchfail') ? benchRun({ state: 'finished', settled: 5, failed: 2, currentLabel: null, detail: 'Terminal could not open.' })
    : has('benchdone') ? benchRun({ state: 'finished', settled: 5, currentLabel: null }) : has('bench') ? benchRun() : null;
  const overview = { layoutChord: 'Alt+Shift+T', displays: [
    { id: display.id, name: 'Built-in Retina Display', workspaces: rows.filter((r) => r.displayId === display.id).map((r, i) => ({ ...r, chord: i < 9 ? `Alt+${i + 1}` : null, label: String(i + 1), layout: ['tiles', 'zones', 'accordion', 'scrolling', 'split', 'main-and-stack', 'float'][i % 7], zoneLayoutName: i === 1 ? 'Wide left' : null, layoutOverride: i === 1 })) },
    { id: 'studio', name: 'Studio Display', workspaces: [{ name: 'Video', showing: true, windows: 2, chord: 'Alt+6', label: '6', layout: 'tiles', layoutOverride: false }, { name: 'Docs', showing: false, windows: 0, chord: null, label: '7', layout: 'main-and-stack', layoutOverride: false }] },
  ] };
  const WIDTHS = { overview: 720, cpu: 380, memory: 380, aiUsage: 400, network: 320, bluetooth: 340, teams: 300, github: 396, battery: 340, volume: 320, clock: 312 };
  const rail = display.layout.startsWith('rail');
  let panel = null, revision = 1, session = 0;
  const state = () => ({ revision, platform: o.platform, display, frontApp: has('nofront') ? null : { pid: 1, name: has('long') ? 'Visual Studio Code Insiders' : 'Code', bundleId: 'com.example.Code', icon: null }, workspaces: { managing: !has('off'), rows }, panel, bench: bench && !window.__benchReady ? { ...bench, state: 'running', durationMs: 1200, id: 7 } : bench });
  const push = () => { revision += 1; emit('bar://state-changed', state()); };
  const NOW = Date.UTC(2026, 4, 14, 9, 41);
  const problem = has('error');
  const bad = has('low');
  const R = {
    bar_state: state,
    bar_panel_open: ({ id }) => { const width = Math.min(WIDTHS[id], innerWidth - 20); setTimeout(() => { session += 1; panel = { id, session, width, height: rail ? innerHeight - 40 : innerHeight - 120, inset: rail ? 8 : 10, lastStart: rail ? Math.max(8, innerHeight - 60) : innerWidth - width - 10, overview: id === 'overview' ? overview : null }; push(); }); },
    bar_panel_fit: ({ height }) => { const wanted = Math.min(Math.ceil(height), innerHeight - 32); if (rail && panel && panel.height !== wanted) { panel = { ...panel, height: wanted, lastStart: Math.max(8, innerHeight - 24 - wanted) }; push(); } },
    bar_panel_close: () => { setTimeout(() => { panel = null; push(); }); }, bar_panel_closed: () => null, bar_panel_pin: () => null, bar_panel_place: () => null, bar_island_draw: () => null, bar_parts_place: () => null, bar_notice_place: () => null, bar_notice_expand: () => null, bar_bench_expand: () => null, bar_focus_pass: () => false,
    bar_switch_workspace: () => { if (problem) throw 'Window management is off.'; }, bar_set_workspace_layout: () => null,
    network_reading: () => ({ revision: 1, wifiOn: !has('low'), connection: bad ? { kind: 'offline', name: null, strength: null, address: null, nameAccess: null } : { kind: 'wifi', name: 'Studio 5G', strength: 3, address: '192.168.1.20', nameAccess: null }, speed: bad ? null : { download: 4_200_000, upload: 310_000 } }),
    bluetooth_reading: () => ({ revision: 1, bluetooth: { state: bad ? 'off' : 'connected', devices: bad ? [] : [{ id: 'a', name: 'Headphones', kind: 'audio', connected: true, battery: 80, switchable: true }, { id: 'b', name: 'Keyboard', kind: 'keyboard', connected: true, battery: 14, switchable: true }, { id: 'c', name: 'Travel mouse', kind: 'mouse', connected: false, battery: null, switchable: true }] } }),
    teams_reading: () => ({ revision: 1, status: { running: !bad, inCall: !bad, unread: bad ? null : { any: true, count: 3 } } }),
    github_reading: () => ({ revision: 1, status: 'ready', login: 'octocat', checkedAt: Date.now() - 120000, count: 'needsYou', repositories: [
      { name: 'octocat/website', card: { name: 'octocat/website', url: 'https://github.com', pushedAt: Date.now() - 3600000, branch: 'main', commits: ['passed', 'passed', 'failed', 'passed', 'running'].map((check, i) => ({ oid: 'a1b2c3' + i, url: 'https://github.com', check })), building: true, brokenSince: null, brokenAtLeast: false, failing: null, pullRequests: 4, drafts: 1, reviews: [{ number: 41, url: 'https://github.com', draft: false, check: 'passed' }], yours: [{ number: 44, url: 'https://github.com', draft: false, check: 'running' }], partial: false, issues: 12, assigned: 2 } },
      { name: 'octocat/api', card: { name: 'octocat/api', url: 'https://github.com', pushedAt: Date.now() - 86400000, branch: 'main', commits: ['failed', 'failed', 'passed'].map((check, i) => ({ oid: 'd4e5f6' + i, url: 'https://github.com', check })), brokenSince: Date.now() - 7200000, brokenAtLeast: false, failing: { name: 'Tests', url: 'https://github.com' }, pullRequests: 0, drafts: 0, reviews: [], yours: [], partial: false, issues: 0, assigned: 0 } }] }),
  };
  if (has('awake') || bad || has('muted') || has('charging')) {
    R.device_reading = () => ({ revision: 1, clock: { time: has('ampm') ? '9:41 AM' : '09:41', minuteMs: NOW, offsetSeconds: 0, firstWeekday: 1 }, battery: { percent: bad ? 9 : 84, power: has('charging') ? { kind: 'charging', minutes: 48 } : { kind: 'discharging', minutes: bad ? 22 : 402 } }, audio: { outputId: 1, name: 'Studio Display', volume: 46, volumeSettable: true, muted: has('muted') || bad, muteSettable: true }, displayAwake: has('awake') ? { sinceMs: NOW - 3600000, stopChord: 'Alt+Shift+D' } : null });
  }
  if (has('ailowest') || bad) {
    const base = inner('ai_usage');
    R.ai_usage = async () => { const usage = await base; return { ...usage, display: has('ailowest') ? 'lowest' : 'byProvider', summary: { ...usage.summary, percent: bad ? 7 : usage.summary.percent, tone: bad ? 'bad' : 'ok', balances: usage.summary.balances.map((b, i) => (bad && i === 1 ? { ...b, percent: 7, tone: 'bad' } : bad && i === 2 ? { ...b, stale: true, ageMinutes: 31 } : b)) } }; };
  } else R.ai_usage = async () => ({ ...(await inner('ai_usage')), display: 'byProvider' });
  if (has('noreading')) {
    R.system_reading = () => ({ revision: 1, cpuPercent: null, cpuHistory: [], memory: null, memoryHistory: [], detail: null });
    R.device_reading = () => ({ revision: 1, clock: null, battery: null, audio: null, displayAwake: null });
    R.network_reading = () => ({ revision: 1, wifiOn: null, connection: null, speed: null });
  }
  window.__scene = {
    push, open: (id) => R.bar_panel_open({ id }),
    finishBench: () => { window.__benchReady = true; push(); },
    notice: (style, extra) => emit('bar://layout-changed', { previous: 'tiles', layout: 'zones', zoneLayoutName: 'Wide left', cycle: ['tiles', 'accordion', 'scrolling', 'zones'], style, stayMs: 60000, ...extra }),
  };
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (cmd === 'plugin:event|listen') { handlers.push(args); return inner(cmd, args); }
    if (o.bar && R[cmd]) return R[cmd](args ?? {});
    return inner(cmd, args);
  };
}
