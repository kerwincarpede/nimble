# Testing standards

Start a bug fix with a failing behavioural test that reproduces the reported problem. Assert the outcome a user or caller depends on. Make the fix and confirm that the same test passes.

## Tiling engine

Use the `Scenario` builder in the engine's test module when a case starts with screens, observed windows and tiling settings. Each step returns the requested moves and the observed frames after applying them. Step again to check that the engine has settled. The property tests vary display geometry, gaps and layouts. Accordion windows may overlap by design.

## Frontend

Use `userEvent.setup()` in each interaction test. Find controls and results by role, label or text. Use synthetic events to supply inputs such as drag geometry, native events and event ordering that jsdom cannot reproduce through user interactions. Inspect style or geometry in the DOM when the test checks visual behaviour.

Use `mockCommands` to fake individual Tauri commands. For Bench and Workspace journeys, use `mockWorkspaceConfig` for saves and subsequent reads. Reopen the page or app to confirm that a fresh backend read shows the saved change.

## Related tests

Run `node scripts/agent-check.mjs changed` from `src/nimble/`. It compares the checkout with its merge-base with `origin/main`, or local `main` if the remote ref is unavailable. It includes staged, unstaged and untracked files. Vitest runs changed tests and tests that import changed source files. Cargo filters unit tests by changed module path and uses the closest enclosing module with tests when a file has none. It also runs changed integration test targets. Shared configuration and removed files can trigger a full suite. Run the desktop harness separately when it applies.

Check the pass, fail and skip summary at the end. Use the [full checks](../development.md#checks) before pushing.

## Performance

CI compares the speed of each merge to `main` with the commit before it and opens an issue when Nimble got slower, so pull requests need no benchmark run. Run the benchmarks yourself when a change is likely to slow down the tiling engine, window or focus actions, Workspace switching, the focus highlight, the Workspace bar, the desktop map or config loading. Give a new hot path its own benchmark. See the [performance checks](../development.md#performance-checks).
