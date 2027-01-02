const soon = new QTimer();
soon.interval = 0;
soon.singleShot = true;
soon.timeout.connect(() => tell('Snapshot', snapshot()));

function changed() {
  soon.start();
}

function follow(window) {
  if (!window || window.popupWindow) return;
  window.frameGeometryChanged.connect(() => {
    if (window.normalWindow && listed(window)) tell('Moved', [number(window), rounded(window.frameGeometry)]);
    else changed();
  });
  let resizing = false;
  if (window.interactiveMoveResizeStarted) window.interactiveMoveResizeStarted.connect(() => {
    resizing = window.resize;
    if (resizing) tell('Resized', [number(window), true]);
  });
  if (window.interactiveMoveResizeFinished) window.interactiveMoveResizeFinished.connect(() => {
    if (resizing) tell('Resized', [number(window), false]);
    resizing = false;
  });
  for (const signal of [
    'captionChanged',
    'minimizedChanged',
    'fullScreenChanged',
    'desktopsChanged',
    'activitiesChanged',
    'transientChanged',
    'windowClassChanged',
    'desktopFileNameChanged',
    'maximizedChanged',
  ]) {
    if (window[signal]) window[signal].connect(changed);
  }
}

workspace.windowList().forEach(follow);
workspace.windowAdded.connect((window) => {
  follow(window);
  changed();
});
for (const signal of [
  'windowRemoved',
  'windowActivated',
  'currentDesktopChanged',
  'currentActivityChanged',
  'desktopsChanged',
  'screensChanged',
  'screenOrderChanged',
  'virtualScreenGeometryChanged',
]) {
  workspace[signal].connect(changed);
}
tell('Snapshot', snapshot());
