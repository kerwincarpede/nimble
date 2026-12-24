// Runs in the page after capture/backend.js. Overrides its sample data for the asked scene.
(o) => {
  const inner = window.__TAURI_INTERNALS__.invoke;
  const handlers = [];
  const emit = (event, payload) => handlers.filter((h) => h.event === event).forEach((h) => window['_' + h.handler]({ event, id: 0, payload }));
  const has = (name) => o.scene.includes(name);
  const display = o.display;
  const NAMES = ['Code', 'Design', 'Plan', 'Chat', 'Mail', 'Music', 'Browser', 'Notes', 'Photos', 'Games', 'Terminal', 'Reading', 'Finance', 'Travel'];
  const LONG = ['Client website relaunch', 'Quarterly planning and budgets', 'Übersetzungsprüfung', 'Research', 'Home'];
  const names = has('long') ? LONG : has('many') ? NAMES : NAMES.slice(0, has('three') ? 3 : has('nine') ? 9 : 5);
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
    R.device_reading = () => ({ revision: 1, clock: { time: has('ampm') ? '12:59 PM' : '09:41', minuteMs: NOW, offsetSeconds: 0, firstWeekday: 1 }, battery: { percent: bad ? 9 : 84, power: has('charging') ? { kind: 'charging', minutes: 48 } : { kind: 'discharging', minutes: bad ? 22 : 402 } }, audio: { outputId: 1, name: 'Studio Display', volume: 46, volumeSettable: true, muted: has('muted') || bad, muteSettable: true }, displayAwake: has('awake') ? { sinceMs: NOW - 3600000, stopChord: 'Alt+Shift+D' } : null });
  }
  if (has('ailowest') || bad) {
    const base = inner('ai_usage');
    R.ai_usage = async () => { const usage = await base; return { ...usage, display: has('ailowest') ? 'lowest' : 'byProvider', summary: { ...usage.summary, percent: bad ? 7 : usage.summary.percent, tone: bad ? 'bad' : 'ok', balances: usage.summary.balances.map((b, i) => (bad && i === 1 ? { ...b, percent: 7, tone: 'bad' } : bad && i === 2 ? { ...b, stale: true, ageMinutes: 31 } : b)) } }; };
  } else R.ai_usage = async () => ({ ...(await inner('ai_usage')), display: 'byProvider' });
  if (has('aistates') || has('aialert')) {
    const base = inner('ai_usage');
    const cap = (name, remaining, minutes, pace, tone = 'ok', behind = null, group = null) => ({ name, group, remaining, tone, resetsAt: NOW + minutes * 60000, resetsInMinutes: minutes, pace, behind });
    const seat = (id, provider, name, detail, limits, rest) => ({ id, provider, name, detail, status: 'fresh', ageMinutes: 1, message: null, limits, warning: null, ...rest });
    const providers = has('aialert') ? [
      seat('a', 'claude', 'Claude', 'Max', [cap('5 hours', 4, 40, 30, 'bad', 26), cap('Weekly', 22, 5200, 51, 'warn', 29)], { warning: { limit: '5 hours', behind: 26, runsOutAt: NOW + 12 * 60000 } }),
      seat('b', 'codex', 'Codex', 'Plus', [cap('5 hours', 91, 190, 63)], { status: 'stale', ageMinutes: 31, message: 'Codex took too long to answer.' }),
      seat('c', 'copilot', 'Copilot', null, [], { status: 'none', ageMinutes: null, message: 'Sign in to Copilot again to see its limits.', signIn: true }),
    ] : [
      seat('a', 'claude', 'Claude', 'Team research account with a long name', [cap('5 hours', 64, 140, 47), cap('Weekly', 30, 5200, 51, 'warn', 21), cap('Weekly', 88, 5200, 51, 'ok', null, 'Large models')], { warning: { limit: 'Weekly', behind: 21, runsOutAt: null } }),
      seat('b', 'codex', 'Codex', 'Plus', [cap('5 hours', 91, 190, 63), cap('Weekly', 58, 7000, 70)], { resets: 2 }),
      seat('c', 'copilot', 'Copilot', null, [], { message: null }),
      seat('d', 'antigravity', 'Antigravity', null, [], { status: 'none', ageMinutes: null, message: 'Antigravity is not signed in.' }),
    ];
    const lowest = { a: has('aialert') ? 4 : 30, b: 58, c: null, d: null };
    R.ai_usage = async () => { const usage = await base; return { ...usage, display: has('ailowest') ? 'lowest' : 'byProvider', refresh: { configured: true, running: has('aistates') }, providers, summary: { ...usage.summary, percent: lowest.a, tone: lowest.a < 10 ? 'bad' : 'warn', provider: 'Claude', limit: 'Weekly', balances: providers.map((entry) => ({ id: entry.id, provider: entry.provider, name: entry.name, percent: entry.status === 'none' ? null : lowest[entry.id], tone: entry.limits.some(({ tone }) => tone === 'bad') ? 'bad' : entry.warning ? 'warn' : 'ok', stale: entry.status === 'stale', ageMinutes: entry.ageMinutes, limit: 'Weekly' })) } }; };
  }
  if (has('critical')) {
    const base = inner('system_reading');
    R.system_reading = async () => { const reading = await base; const GB = 1024 ** 3; return { ...reading, cpuPercent: 97, cpuHistory: Array.from({ length: 30 }, (_, i) => Math.min(100, 30 + i * 3)), memory: { usedBytes: 23.1 * GB, totalBytes: 24 * GB, usedPercent: 96 }, memoryHistory: Array.from({ length: 30 }, (_, i) => Math.min(96, 60 + i * 2)), detail: { ...reading.detail, coreLoad: [100, 98, 100, 96, 91, 88, 95, 74, 82, 69], pressure: 'critical', swap: { usedBytes: 3.4 * GB, totalBytes: 4 * GB } } }; };
  }
  const github = ['empty', 'missing', 'signedOut'].find((status) => has(`gh${status.toLowerCase()}`));
  if (github) R.github_reading = () => ({ revision: 1, status: github, login: null, checkedAt: null, count: 'needsYou', repositories: [] });
  if (has('ghlimit')) {
    const base = R.github_reading();
    R.github_reading = () => ({ ...base, stale: true, checkedAt: Date.now() - 1560000, retryAt: Date.now() + 840000, repositories: [...base.repositories, { name: 'octocat/a-repository-with-a-very-long-name-indeed', card: null }] });
  }
  if (has('noreading')) {
    R.system_reading = () => ({ revision: 1, cpuPercent: null, cpuHistory: [], memory: null, memoryHistory: [], detail: null });
    R.device_reading = () => ({ revision: 1, clock: null, battery: null, audio: null, displayAwake: null });
    R.network_reading = () => ({ revision: 1, wifiOn: null, connection: null, speed: null });
  }
  if (has('hot') || has('crit')) R.system_reading = () => { const base = inner('system_reading'); return base.then((r) => ({ ...r, cpuPercent: has('crit') ? 96 : 78, cpuHistory: r.cpuHistory.map((v, i) => Math.min(100, v + i * (has('crit') ? 2.6 : 1.9) | 0)), detail: { ...r.detail, coreLoad: [98, 91, 72, 40, 64, 27, 55, 88, 21, 34], pressure: has('crit') ? 'critical' : 'warning' } })); };
  if (has('full')) R.device_reading = () => ({ revision: 1, clock: { time: '09:41', minuteMs: NOW, offsetSeconds: 0, firstWeekday: 1 }, battery: { percent: 100, power: { kind: 'charged' } }, audio: { outputId: 1, name: 'Studio Display', volume: 100, volumeSettable: true, muted: false, muteSettable: true }, displayAwake: null });
  if (has('worn')) { R.battery_health = () => ({ cycleCount: 912, maxCapacity: 74, condition: 'serviceRecommended', temperature: 34 }); R.battery_history = () => inner('battery_history').then((s) => s.map((x, i) => ({ ...x, percent: i < 5 ? 12 - i : x.percent }))); }
  if (has('aistates') || has('aiwait') || has('ainone') || has('aichecking')) {
    const at = (min) => Math.floor(Date.now() / 1000) + min * 60;
    const lim = (name, remaining, mins, pace, tone = 'ok', behind = null, group = null) => ({ name, group, remaining, tone, resetsAt: mins === null ? null : at(mins), resetsInMinutes: mins, pace, behind });
    const states = [
      { id: 'claude', provider: 'claude', name: 'Claude', detail: 'Max 20x', status: 'fresh', ageMinutes: 1, message: null, limits: [lim('5-hour', 9, 42, 38, 'bad', 29), lim('Weekly', 34, 5200, 52, 'warn', 18), lim('Weekly · OAuth apps', 97, 5200, 99)], warning: { limit: 'Claude 5-hour', behind: 29, runsOutAt: at(18) } },
      { id: 'codex', provider: 'codex', name: 'Codex', detail: 'Plus', status: 'stale', ageMinutes: 31, message: null, limits: [lim('5-hour', 94, 0, 0), lim('Weekly', 48, 4600, 56, 'ok', 8)], warning: { limit: 'Codex Weekly', behind: 8, runsOutAt: at(2600) }, resets: 2 },
      { id: 'copilot', provider: 'copilot', name: 'Copilot', detail: 'Individual', status: 'fresh', ageMinutes: 3, message: null, limits: [lim('Premium requests', 81, 24500, 55), lim('Completions · Unlimited', 100, null, null), lim('Chat · Unlimited', 100, null, null)], warning: null },
    ];
    const waits = [
      { ...states[0], retryAt: at(12), status: 'stale', ageMinutes: 14, message: 'Claude asked Nimble to wait.', warning: null, resets: 0 },
      { id: 'agy', provider: 'antigravity', name: 'Antigravity', detail: null, status: 'fresh', ageMinutes: 2, message: null, limits: [lim('Weekly', 62, 3000, 40, 'ok', null, 'Gemini models'), lim('Weekly', 81, 3000, 40, 'ok', null, 'Claude and other models')], warning: null },
      { id: 'codex', provider: 'codex', name: 'Codex', detail: null, status: 'none', ageMinutes: null, message: 'Sign in to Codex again to check this account.', limits: [], warning: null, signIn: true },
    ];
    R.ai_usage = async () => { const usage = await inner('ai_usage'); return { ...usage, display: 'byProvider', refresh: { configured: !has('ainone'), running: has('aichecking') }, summary: { ...usage.summary, percent: 9, tone: 'bad', balances: has('ainone') ? [] : usage.summary.balances.map((b, i) => (i === 0 ? { ...b, percent: 9, tone: 'bad' } : i === 1 ? { ...b, percent: 48, stale: true, ageMinutes: 31 } : b)) }, providers: has('ainone') ? [] : has('aiwait') ? waits : states }; };
  }
  if (has('ghstale') || has('ghempty') || has('ghout') || has('ghmissing') || has('ghbad')) {
    const base = R.github_reading();
    R.github_reading = () => has('ghempty') ? { revision: 1, status: 'empty', repositories: [] } : has('ghout') ? { revision: 1, status: 'signedOut', repositories: [] } : has('ghmissing') ? { revision: 1, status: 'missing', repositories: [] }
      : { ...base, stale: has('ghstale'), retryAt: has("ghstale") ? Math.floor(Date.now() / 1000) + 720 : null, repositories: [{ name: 'octocat/website', card: { ...base.repositories[0].card, building: false, commits: base.repositories[0].card.commits.slice(0, 3), brokenSince: Math.floor(Date.now() / 1000) - 7200, failing: { name: 'Desktop tests on every platform', url: 'https://github.com' }, partial: true } }, { name: 'octocat/a-repository-with-a-very-long-name', card: null }] };
  }
  if (has('netask')) R.network_reading = () => ({ revision: 1, wifiOn: true, connection: { kind: 'wifi', name: null, strength: 1, address: '192.168.1.20', nameAccess: 'ask' }, speed: { download: 4200000, upload: 310000 } });
  if (has('fail')) for (const name of ['open_activity_monitor', 'ai_usage_refresh', 'open_network_settings', 'open_bluetooth_settings', 'open_teams', 'set_audio_output', 'bluetooth_connect', 'bluetooth_set_connected']) R[name] = () => { throw 'This could not be done. Try again in a moment.'; };
  window.__scene = {
    push, open: (id) => R.bar_panel_open({ id }),
    catchBench: () => emit('bar://bench-caught', { profileId: 'shop', color: 4, glyph: 'square', at: Date.now() }),
    finishBench: () => { window.__benchReady = true; push(); },
    notice: (style, extra) => emit('bar://layout-changed', { previous: 'tiles', layout: 'zones', zoneLayoutName: 'Wide left', cycle: ['tiles', 'accordion', 'scrolling', 'zones'], style, stayMs: 60000, ...extra }),
  };
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (cmd === 'plugin:event|listen') { handlers.push(args); return inner(cmd, args); }
    if (o.bar && R[cmd]) return R[cmd](args ?? {});
    return inner(cmd, args);
  };
}
