const open = workspace.windowList().filter(listed);

function find(id) {
  return open.find((window) => number(window) === id);
}

function place(window, frame) {
  if (window.tile) window.tile = null;
  if (window.maximizeMode !== 0) window.setMaximize(false, false);
  window.frameGeometry = frame;
}

function minimise(window, minimised) {
  window.minimized = minimised;
  open
    .filter((own) => own.transientFor && number(own.transientFor) === number(window))
    .forEach((own) => minimise(own, minimised));
}

function activate(window) {
  window.minimized = false;
  if (!here(window)) {
    const desktop = Array.from(window.desktops)[0];
    if (desktop) workspace.currentDesktop = desktop;
    const activity = Array.from(window.activities)[0];
    if (activity) workspace.currentActivity = activity;
  }
  workspace.activeWindow = window;
}

const missing = [];
for (const step of steps) {
  const window = step.surface ? open.find((own) => own.pid === nimble.pid && own.caption === step.surface) : find(step.id);
  if (!window) {
    missing.push(step.id || 0);
    continue;
  }
  if (step.surface) {
    window.noBorder = true;
    window.keepAbove = true;
  }
  if (step.frame) place(window, step.frame);
  if (step.minimised !== undefined) minimise(window, step.minimised);
  if (step.focus) activate(window);
  if (step.handBack && ownSurface(workspace.activeWindow) && !window.minimized && here(window)) {
    workspace.activeWindow = window;
  }
  if (step.raise) workspace.raiseWindow(window);
  if (step.close) window.closeWindow();
}
tell('Done', {
  snapshot: snapshot(),
  pointer: [Math.round(workspace.cursorPos.x), Math.round(workspace.cursorPos.y)],
  missing: missing,
});
