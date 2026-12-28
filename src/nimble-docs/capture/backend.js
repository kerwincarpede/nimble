// Runs in the page before Nimble's built frontend. Answers its Tauri commands with sample data.
(opts) => {
  const GLYPH = {
    Browser: ['#2f7cf6', '<circle cx="32" cy="32" r="15"/><path d="M17 32h30M32 17c9 9 9 21 0 30M32 17c-9 9-9 21 0 30"/>'],
    Code: ['#5b46e0', '<path d="M26 21 15 32l11 11M38 21l11 11-11 11"/>'],
    Terminal: ['#20232b', '<path d="m18 22 10 10-10 10M32 43h14"/>'],
    Chat: ['#12a56b', '<path d="M16 19h32v22H31l-9 8v-8h-6z"/>'],
    Calendar: ['#e5484d', '<path d="M17 20h30v27H17zM17 29h30M25 15v8M39 15v8"/>'],
    Notes: ['#e6a100', '<path d="M19 16h26v32H19zM25 25h14M25 32h14M25 39h8"/>'],
    Music: ['#e0408f', '<path d="M25 43V19l20-4v24"/><circle cx="21" cy="43" r="4"/><circle cx="41" cy="39" r="4"/>'],
    Design: ['#f0622d', '<circle cx="26" cy="27" r="10"/><path d="M31 30h16v16H31z"/>'],
    Mail: ['#1d93d2', '<path d="M15 20h34v25H15zM15 21l17 14 17-14"/>'],
  };
  const icon = (n) => GLYPH[n] ? 'data:image/svg+xml;base64,' + btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 64 64"><rect x="3" y="3" width="58" height="58" rx="14" fill="${GLYPH[n][0]}"/><g fill="none" stroke="#fff" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round">${GLYPH[n][1]}</g></svg>`) : null;
  const id = (n) => ({ kind: 'bundleId', id: 'com.example.' + n });
  const nameOf = (a) => a.id?.split('.').pop();
  const none = { type: 'unavailable' };
  const action = (n, key) => ({ id: key, label: n, targets: { macos: { type: 'app', app: id(n) }, windows: none, linux: none } });
  const LAPTOP = { id: 'built-in', name: 'Built-in Retina Display', primary: true, builtIn: true, workArea: { x: 0, y: 38, width: 1728, height: 1079 }, resolution: [3456, 2234] };
  const STUDIO = { id: 'studio', name: 'Studio Display', primary: false, builtIn: false, workArea: { x: 1728, y: 30, width: 2560, height: 1410 }, resolution: [5120, 2880] };
  const displays = [LAPTOP, STUDIO];
  const bench = (bid, name, color, glyph, desk, items) => ({
    id: bid, name, color, glyph, landingDesk: desk,
    items: items.map(([n]) => action(n, `${bid}-${n}`)),
    layouts: [{ platform: 'macos', displays: ['built-in', 'studio'], displayNames: { 'built-in': LAPTOP.name, studio: STUDIO.name }, displayWorkAreas: { 'built-in': LAPTOP.workArea, studio: STUDIO.workArea },
      placements: items.map(([n, d, x, y, width, height]) => ({ id: `slot-${bid}-${n}`, itemId: `${bid}-${n}`, title: '', displayId: d, rect: { x, y, width, height }, desk })) }],
  });
  const profiles = [
    bench('shop', 'Online shop', 4, 'square', 'Code', [['Browser', 'studio', 0, 0, 50, 100], ['Code', 'studio', 50, 0, 50, 100], ['Terminal', 'built-in', 0, 0, 100, 100]]),
    bench('photo', 'Photo edit', 2, 'tri', 'Design', [['Design', 'studio', 0, 0, 66.67, 100], ['Notes', 'studio', 66.67, 0, 33.33, 100], ['Music', 'built-in', 0, 0, 100, 100]]),
    bench('week', 'Week ahead', 1, 'bars', 'Plan', [['Calendar', 'studio', 0, 0, 66.67, 100], ['Notes', 'studio', 66.67, 0, 33.33, 100], ['Music', 'built-in', 0, 0, 100, 100]]),
  ];
  const act = (key, n) => ({ type: 'action', key, action: action(n, 'go-' + n) });
  const open = (key, label, macos) => ({ type: 'action', key, action: { id: 'go-' + label, label, targets: { macos, windows: none, linux: none } } });
  const run = (key, pid, label) => ({ type: 'workspace', key, label, profileId: pid, mode: 'switch' });
  const leaders = [{ id: 'main', name: 'Main', trigger: { key: 'MetaRight', mode: 'tap', holdMs: 300 }, helpMode: 'always', helpDelayMs: 0,
    items: [act('b', 'Browser'), act('c', 'Code'), act('m', 'Music'), open('f', 'Photos', { type: 'folder', path: '~/Pictures/Shop' }), open('a', 'Agenda', { type: 'url', url: 'https://calendar.example.com' }), open('t', 'Server', { type: 'command', command: { mode: 'shell', script: 'npm run dev', cwd: '~/shop', env: [], timeoutMs: 60000, maxOutputBytes: 65536 } }), run('s', 'shop', 'Online shop'), run('w', 'week', 'Week ahead')] }];
  const ws = (name, color, layout, n) => ({ name, color, layout, displays: [], enter: [], leave: [], keys: [{ chord: `Alt+${n}`, scope: 'direct', command: `workspace-switch ${name}` }], benches: profiles.filter((p) => p.landingDesk === name).map((p) => ({ name: p.name, landing: true, placements: p.items.length })), commands: [] });
  const workspaces = [ws('Code', '#3d6882', 'tiles', 1), ws('Design', '#a9761a', 'zones', 2), ws('Plan', '#2c7a68', 'tiles', 3), ws('Chat', '#685887', 'accordion', 4)];
  const st = (name, displayId, active, focused, apps, activeLayout) => ({ name, displayId, fallback: false, active, focused, members: apps.length, parked: active ? 0 : apps.length, apps, activeLayout, zoneWindows: [] });
  const direct = Object.fromEntries(workspaces.flatMap((w, i) => [[`Alt+${i + 1}`, `workspace-switch ${w.name}`], [`Alt+Shift+${i + 1}`, `workspace-move ${w.name}`]]));
  const highlight = { enabled: true, signals: true, hideInFullScreen: true, hideWhileMoving: false, ignore: [], presets: [] };
  const tiling = { inner: 8, outer: 10, layout: 'tiles', shortcuts: { direct }, animation: { retile: true, duration: 180 }, highlight };
  const status = { ownership: 'manager', capabilities: { management: true, layout: true, drag: true, animation: true, automation: true }, enabled: true, paused: false, permission: true, conflict: null, tiledWindows: 9, workspaceMode: 'isolated', hooks: {}, displays, knownDisplays: displays.map(({ id, name }) => ({ id, name })), pendingExclusionReleases: [],
    workspaces: [st('Code', 'studio', true, true, ['Browser', 'Code', 'Terminal'], 'tiles'), st('Design', 'studio', false, false, ['Design', 'Notes'], 'zones'), st('Plan', 'built-in', true, false, ['Calendar', 'Mail'], 'tiles'), st('Chat', 'built-in', false, false, ['Chat', 'Music'], 'accordion')] };
  const live = { folder: '~/.config/nimble', revision: 'r1', problem: null, notice: null, upgraded: false, upgradeError: null, benches: profiles.map((p) => p.name), workspaces, overlay: '', tiling, leaderKeys: [], status };
  const menu = { place: 'center', screen: 'pointer', seeThrough: 30, roundness: 16, motion: 'off', toggleApps: true, ...opts.menu };
  const leaderSnap = { config: { leaders: opts.leader ? [opts.leader] : leaders }, revision: 'l1', recoveredFrom: null, ...(opts.overlay && { activation: { leader: opts.leader ?? leaders[0], revision: 'l1', path: [], capture: 1 }, keys: [] }) };
  const b0 = profiles[opts.bench ?? 0];
  const activation = (n) => ({ id: 1, profileId: b0.id, profileName: b0.name, mode: 'switch', state: n >= 3 ? 'finished' : 'running', items: b0.items.map((it, i) => ({ id: it.id, label: it.label, result: { state: i < n ? 'completed' : i === n ? 'running' : 'pending' }, placements: i < n ? [{ state: 'restored', message: `Window restored on ${i < 2 ? STUDIO.name : LAPTOP.name}.` }] : [] })), layout: n >= 3 ? { state: 'restored', message: 'All windows are in place.' } : null });
  const apps = Object.keys(GLYPH).map((n) => ({ name: n, app: id(n) }));
  // A new Mac has no Workspace bar yet and shows its menu bar.
  const barChoice = opts.fresh ? { enabled: false, menuBarAutoHide: false, menuBarHiddenByNimble: false } : {};
  const R = {
    gnome_extension: () => ({ state: 'notNeeded' }), reduced_motion: () => null, set_main_window_standalone: () => null, app_info: () => ({ name: 'nimble', version: opts.version }), theme: () => opts.theme, bar_glass_update: () => null, text_scale: () => 100, fake_update: () => null, check_update: () => null, update_channel: () => 'stable',
    statistics: () => ({ confirmed: !opts.fresh, share: true, doNotTrack: false, sends: true }), statistics_preview: () => JSON.stringify({ schema: 1 }, null, 2), set_share_statistics: () => null, confirm_statistics: () => null,
    bar_settings: ({ enabled, hideMenuBar }) => {
      if (enabled !== undefined) barChoice.enabled = enabled;
      if (hideMenuBar !== undefined) barChoice.menuBarAutoHide = barChoice.menuBarHiddenByNimble = hideMenuBar;
      return { ...opts.barStatus, ...barChoice };
    }, highlight_request: { support: () => ({ backend: 'macos', compositor: null, composited: true, autoRadius: 10 }) },
    live_workspace_request: { load: () => ({ ...live }), status: () => status, edit: () => live, manage: () => live, recordKeys: () => null },
    runtime_request: { platform: () => 'macos', load: () => ({ folder: live.folder, revision: 'r1', document: { version: 1, namespaces: { tiling, highlight } }, recoveredFrom: null }), revision: () => live.revision, saveNamespace: ({ namespace, value }) => { if (namespace === 'tiling') Object.assign(live, { tiling: value, revision: live.revision + '+' }); return { revision: live.revision }; }, files: () => [], vscode: () => false, setting: ({ key }) => (/highlight/i.test(key) ? highlight : null), setSetting: () => ({ revision: 'r1' }), barSupport: () => ({ showsBar: true, reservesSpace: true }), keyLayout: () => ({ labels: {}, missing: [], modifierTypes: false, question: 'Slash', gnome: false, places: {} }), startAtLogin: () => true, resumeWindowManagementAtLogin: () => true, background: () => ({ tray: true, loginItemBlocked: false }), firstRun: () => false, permissions: () => ({ accessibility: 'allowed', inputMonitoring: 'allowed' }) },
    leader_request: { status: () => ({ defaultTrigger: null, error: null, suggestions: [], nativeInput: true, nativeError: null, portal: { state: 'notUsed' }, hyper: { supported: true, enabled: false, active: false, error: null } }), load: () => leaderSnap, validate: () => null, saveConfig: () => ({ revision: 'l1' }), menuSettings: () => menu, setMenuSettings: () => menu, menuLook: () => opts.look ?? null, reveal: () => null, handOff: () => null, dismiss: () => null, activate: () => null },
    workspace_request: { status: () => ({ profiles: true }), load: () => ({ folder: live.folder, revision: 'w1', recoveredFrom: null, config: { profiles }, profileErrors: {} }), displays: () => ({ platform: 'macos', displays, wayland: false, unavailable: null, managesWorkspaces: true }), deskNames: () => workspaces.map((w) => w.name), deskIds: () => workspaces.map((w) => ({ id: w.name.toLowerCase(), name: w.name })), deskColors: () => Object.fromEntries(workspaces.map((w) => [w.name, w.color])), appRules: () => ({ folder: live.folder, revision: 'r1', problem: null, float: [], exclude: [], builtInExclusions: [], returnReopenedApps: true, pendingReleases: [], problems: [] }), excludedApps: ({ apps }) => apps.map(() => false), lastApp: () => null, activation: () => (opts.run == null ? null : activation(opts.run)), apps: () => apps, checkApps: ({ apps }) => apps.map(() => true), appIcons: ({ apps }) => apps.map((a) => icon(nameOf(a))), bundleNames: ({ bundleIds }) => bundleIds.map((b) => b.split('.').pop()), openWindows: () => ({ available: true, reason: null, displays, windows: [] }), activity: () => [] },
  };
  // The Workspace bar: invented readings on 14 May, at 09:41.
  const GB = 1024 ** 3, NOW = Date.UTC(2026, 4, 14, 9, 41), wave = (n, base, swing) => Array.from({ length: n }, (_, i) => Math.round(base + swing * (Math.sin(i / 2.7) + Math.sin(i / 1.3 + 2) * .6)));
  const row = (name, displayId, showing, windows, position) => ({ name, displayId, showing, windows, label: String(position) });
  const barState = (panel, revision = 1) => ({ revision, panel, bench: opts.benchRun ?? null, frontApp: { pid: 1, name: 'Code', bundleId: 'com.example.Code', icon: icon('Code') },
    display: { id: 'built-in', notchWidth: 0, notchHeight: 0, notchOffset: 0, layout: 'capsules', narrow: false, shape: { side: 'top', length: 'floating', thickness: 30, margin: 4, radius: 9, align: 'centre', finish: 'plain', start: ['frontApp', 'ai'], centre: ['workspaces'], end: ['cpu', 'memory', 'battery', 'volume', 'clock'] }, widgets: ['frontApp', 'ai', 'cpu', 'memory', 'battery', 'volume', 'clock'].map((w) => ({ id: w, enabled: true })), ...opts.display },
    workspaces: { managing: true, rows: [row('Code', 'built-in', true, 3, 1), row('Design', 'built-in', false, 2, 2), row('Plan', 'built-in', false, 2, 3), row('Chat', 'built-in', false, 2, 4)] } });
  const limit = (name, remaining, resetsInMinutes, pace, tone = 'ok', behind = null) => ({ name, group: null, remaining, tone, resetsAt: NOW / 1000 + resetsInMinutes * 60, resetsInMinutes, pace, behind });
  const provider = (pid, name, detail, limits) => ({ id: pid, name, detail, status: 'fresh', ageMinutes: 1, message: null, limits, warning: null });
  const balance = (pid, name, percent, lim, tone = 'ok') => ({ id: pid, name, percent, tone, stale: false, ageMinutes: 1, limit: lim });
  const bar = {
    bar_state: () => barState(null), bar_panel_fit: () => null, bar_panel_place: () => null, bar_parts_place: () => null, bar_tooltips: () => null, bar_pointer_position: () => [0, 0], bar_release: () => null,
    bar_panel_open: ({ id: panel }) => void setTimeout(() => emit('bar://state-changed', barState({ id: panel, session: 1, width: panel === 'aiUsage' ? 440 : 400, height: 800, inset: 6, lastStart: innerWidth - (panel === 'aiUsage' ? 446 : 406), overview: null }, 2))),
    device_reading: () => ({ revision: 1, clock: { time: '09:41', minuteMs: NOW, offsetSeconds: 0, firstWeekday: 1 }, battery: { percent: 84, power: { kind: 'discharging', minutes: 402 } }, audio: { outputId: 1, name: 'Studio Display', volume: 46, volumeSettable: true, muted: false, muteSettable: true }, displayAwake: null }),
    audio_outputs: () => [{ id: 1, name: 'Studio Display' }, { id: 2, name: 'Built-in speakers' }, { id: 3, name: 'Headphones' }],
    battery_history: () => Array.from({ length: 25 }, (_, i) => ({ at: Date.now() / 1000 - (24 - i) * 1800, percent: [62, 58, 55, 51, 46, 42, 47, 58, 69, 79, 88, 95, 100, 100, 100, 100, 99, 97, 95, 93, 91, 90, 88, 86, 84][i], onPower: i > 5 && i < 16 })),
    battery_health: () => ({ cycleCount: 48, maxCapacity: 98, condition: 'normal', temperature: 29 }),
    system_reading: () => ({ revision: 1, cpuPercent: 23, cpuHistory: [...wave(29, 22, 9), 23], memory: { usedBytes: 14.2 * GB, totalBytes: 24 * GB, usedPercent: 59 }, memoryHistory: [...wave(29, 58, 2), 59],
      detail: { coreLoad: [38, 31, 12, 9, 44, 27, 16, 8, 21, 14], coreCounts: [{ kind: 'performance', count: 4 }, { kind: 'efficiency', count: 6 }], memory: { appsBytes: 9.1 * GB, wiredBytes: 2.9 * GB, compressedBytes: 2.2 * GB, cachedBytes: 6.4 * GB }, pressure: 'normal',
        busiestApps: [['Code', 92], ['Browser', 64], ['Design', 38], ['Music', 21], ['Terminal', 12], ['Chat', 8], ['Notes', 3]].map(([name, cpuTenths], i) => ({ pid: i + 10, name, cpuTenths })), largestApps: [['Browser', 3.4], ['Design', 2.1], ['Code', 1.6], ['Chat', .8], ['Music', .5], ['Calendar', .3], ['Notes', .2]].map(([name, g], i) => ({ pid: i + 10, name, bytes: g * GB })), swap: { usedBytes: 0, totalBytes: GB }, systemMonitor: 'Activity Monitor' } }),
    ai_usage: () => ({ revision: 1, display: 'lowest', refresh: { configured: true, running: false }, summary: { percent: 58, tone: 'ok', stale: false, ageMinutes: 1, provider: 'Codex', limit: '5-hour', balances: [balance('claude', 'Claude', 88, '5-hour'), balance('codex', 'Codex', 58, '5-hour'), balance('copilot', 'Copilot', 81, 'Monthly')] },
      providers: [provider('claude', 'Claude', null, [limit('5-hour', 88, 190, 63), limit('Weekly', 72, 5200, 52)]), provider('codex', 'Codex', null, [limit('5-hour', 58, 130, 43), limit('Weekly', 94, 9000, 89)]), provider('copilot', 'Copilot', null, [limit('Monthly', 81, 24500, 55)])] }),
  };
  if (opts.bar) Object.assign(R, bar);
  // A new install, for the setup screenshots.
  if (opts.fresh) {
    leaders.length = profiles.length = workspaces.length = 0;
    Object.assign(status, { ownership: 'disabled', enabled: false, workspaces: [] });
    tiling.shortcuts = {};
  }
  const handlers = [], emit = (event, payload) => handlers.filter((h) => h.event === event).forEach((h) => window['_' + h.handler]({ event, id: 0, payload }));
  const label = opts.bar ? 'bar-local' : opts.overlay ? 'overlay' : 'main';
  const missing = (window.__missing = []);
  let n = 0;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label }, currentWebview: { label } },
    transformCallback: (cb) => { const k = ++n; window['_' + k] = cb; return k; }, unregisterCallback: () => {}, convertFileSrc: (p) => p,
    invoke: async (cmd, args) => {
      if (cmd === 'plugin:event|listen') { handlers.push(args); return ++n; }
      if (cmd.startsWith('plugin:')) return null;
      const h = R[cmd]; const kind = args?.request?.kind;
      const f = typeof h === 'function' ? h : h?.[kind];
      if (!f) { missing.push(cmd + ':' + (kind ?? '')); throw new Error('No sample for ' + cmd + ' ' + kind); }
      return f(args?.request ?? args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  const saved = { 'nimble.view': opts.view ?? 'workspaces', ...(!opts.fresh && { 'nimble.setupDismissed': '1' }), 'nimble.workspaces.guideHidden': 'true', ...opts.saved };
  for (const k in saved) localStorage.setItem(k, saved[k]);
}
