# Theme renders (temporary)

Draws the real Workspace bar, its panels, notices and Bench runs, the Leader menu and the Themes page in Chromium with sample data. Remove this folder before the pull request.

Run it from `src/nimble`. It starts its own Vite server on a free port and closes it. A comma list draws every combination.

```sh
node render/render.mjs --theme=folio --mode=dark,light --palette=all
node render/render.mjs --theme=folio --edge=top,bottom,left,right --notch=none,camera,drawn
node render/render.mjs --theme=folio --panel=overview,cpu,memory,aiUsage,battery,volume,clock,network,bluetooth,teams,github --widgets=all --width=1728
node render/render.mjs --theme=folio --scene=many,long,long+many,displays,empty,labels,off,error,bench,benchdone,benchfail,caught,noticedrop,noticebar,noticeall,noticesent,noticestep
node render/render.mjs --theme=folio --scene=low,charging,muted,awake,ailowest,noreading,nofront,hover,focus,last,ampm
node render/render.mjs --theme=folio --panel=aiUsage --scene=aistates,aiwait,ainone,aichecking,fail
node render/render.mjs --theme=folio --panel=cpu,memory --scene=hot,crit,fail
node render/render.mjs --theme=folio --widgets=all --panel=github --scene=ghstale,ghempty,ghout,ghmissing,ghbad
node render/render.mjs --theme=folio --panel=battery --scene=full,worn
node render/render.mjs --what=menu --theme=folio --palette=all
node render/render.mjs --what=page --theme=folio
```

- `--out=<folder>`: default `.playwright-mcp/render` in the worktree.
- `--width=1280,1728`: under 1500 the bar is narrow. `--height`, `--scale` (2), `--jobs` (4), `--wait` (500 ms).
- `--widgets=default|all|cpu+clock+github`, `--percentages=off`, `--platform=macos|windows|linux`.
- `--motion=on`: animations run. Otherwise reduced motion applies.
- `--full`: the whole display instead of the bar or panel.
- Join scenes with `+`, such as `--scene=many+low`.

It needs `playwright-core`: it looks in `PLAYWRIGHT_FROM`, then `/opt/playwright-mcp`. `CHROME` overrides the browser.

The page draws no desktop blur, so glass looks flatter than on a real display. The camera is not drawn: with `--notch=camera` leave its place, 185 to 192 px in the middle of the bar, free.
