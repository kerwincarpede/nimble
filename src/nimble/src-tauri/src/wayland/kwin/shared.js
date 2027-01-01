function tell(method, value) {
  callDBus(nimble.name, nimble.path, nimble.interface, method, nimble.token, JSON.stringify(value));
}

function number(window) {
  return parseInt(String(window.internalId).replace('{', '').slice(0, 8), 16) || 1;
}

function rounded(rect) {
  return {
    x: Math.round(rect.x),
    y: Math.round(rect.y),
    width: Math.round(rect.width),
    height: Math.round(rect.height),
  };
}

function here(window) {
  const desktops = Array.from(window.desktops || []);
  const activities = Array.from(window.activities || []);
  return (
    (desktops.length === 0 || desktops.indexOf(workspace.currentDesktop) >= 0) &&
    (activities.length === 0 || activities.indexOf(workspace.currentActivity) >= 0)
  );
}

function listed(window) {
  return Boolean(window) && window.managed && !window.deleted && !window.popupWindow;
}

function ownSurface(window) {
  return listed(window) && window.pid === nimble.pid && !window.caption;
}

function beneath(surface) {
  if (!ownSurface(surface)) return null;
  const top = Array.from(workspace.stackingOrder)
    .reverse()
    .find(
      (window) =>
        listed(window) &&
        window.normalWindow &&
        !ownSurface(window) &&
        !window.minimized &&
        !window.keepAbove &&
        here(window),
    );
  return top ? number(top) : 0;
}

function apart(a, b) {
  return (
    Boolean(a && b) &&
    [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].some((side) => Math.abs(side) >= 1)
  );
}

function framed(window) {
  return (
    apart(window.frameGeometry, window.clientGeometry) ||
    apart(window.frameGeometry, window.bufferGeometry)
  );
}

function describe(window) {
  return {
    id: number(window),
    pid: window.pid,
    title: String(window.caption || ''),
    wmClass: String(window.resourceClass || ''),
    appId: String(window.desktopFileName || ''),
    frame: rounded(window.frameGeometry),
    minimised: window.minimized,
    normal: window.normalWindow,
    transient: window.transient,
    resizable: window.resizeable,
    fullscreen: window.fullScreen,
    maximised: window.maximizeMode === 3,
    fixedSize: !window.resizeable && !window.fullScreen && framed(window),
    nimble: window.pid === nimble.pid,
    currentWorkspace: here(window),
    everywhere: Array.from(window.desktops || []).length === 0,
  };
}

function snapshot() {
  const main = Array.from(workspace.screenOrder)[0];
  const active = workspace.activeWindow;
  return {
    displays: Array.from(workspace.screens).map((screen) => ({
      id: screen.name,
      name: [screen.manufacturer, screen.model].filter(Boolean).join(' ') || screen.name,
      frame: rounded(screen.geometry),
      workArea: rounded(workspace.clientArea(KWin.MaximizeArea, screen, workspace.currentDesktop)),
      scale: screen.devicePixelRatio,
      primary: screen === main,
    })),
    windows: workspace.windowList().filter(listed).map(describe),
    active: listed(active) && !active.desktopWindow && !active.dock ? number(active) : 0,
    beneath: beneath(active),
  };
}
