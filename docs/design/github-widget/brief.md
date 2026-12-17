# Brief: a GitHub widget for the Workspace bar

You are one of three designers (GPT-6.3 Astra, Gemini 4 Neon and Claude Opus 5.5) working on the same brief at the same time. Each of you has your own worktree and branch. This round produces **design mockups only**. The owner picks one design, or combines the best parts, and that design is built afterwards.

Read `AGENTS.md` first, then `docs/standards/design.md` and `docs/standards/writing.md`.

## The owner's words

"I want to add a widget that shows me info about my GitHub repos that I add. It needs to be a super easy, concise and clear capsule. It needs to support multiple repositories, so I need to be able to add repositories and remove repositories, and it should show me the same details for each one. For each repo, come up with something cool: a way to show my issues and open pull requests, any other stats that might make it look cool, and breaking builds in GitHub Actions."

## Agreed scope

**Widget.** **GitHub** is an opt-in capsule that starts hidden in every theme, like Network, Bluetooth and Teams. You show it from **Arrange…** beside **Widgets**, and set it up with **Configure…**, like AI usage.

**Repositories.** You add a repository by typing `owner/name` or pasting any github.com URL for it. Nimble checks it once when you add it. You can remove a repository, and Undo brings it back. Reordering is welcome. Every repository shows the same details.

**Capsule: small, clear and readable at a glance.**
- It shows the GitHub mark plus one number: **Needs you**. That number is the PRs waiting for your review plus your own open PRs whose checks are failing. With nothing to do, it shows no number.
- The mark's colour shows default-branch build health across all repositories: red if any is failing, amber if any is building, neutral when everything is green.
- Hovering shows a short summary for each repository.
- Show states for: no repositories yet, `gh` missing or signed out, stale or waiting after a rate limit, and a repository that no longer exists or that you can't access.

**Panel: one card or row per repository. Make it look great.**
- **Build health.** The last 10 default-branch commits as a strip of pass, fail or running pips (from each commit's check rollup). When the head commit fails, show "Broken for 2 h" and the failing workflow name.
- **Pull requests.** The open count, split into **Review requested** (from you), **Yours**, each with its check state, and **Drafts**.
- **Issues.** The open count and **Assigned to you**.
- **Extras, if they earn their place.** Last push ("2 h ago"), latest release, and stars. You may propose one other "cool" stat, but it must come from the same single request.
- Every row opens the matching github.com page in the browser.
- Include **Refresh** and a "Checked 3 min ago" line, like AI usage.

**Settings (Configure…).** A list of repositories with add and remove, **Check every** (1, 2, 5, 10, 15 or 30 minutes, starting at 5), the sign-in status ("Using the GitHub CLI sign-in for @user"), and what to do when `gh` is missing.

**Sign-in.** Nimble uses `gh auth token`, the same as the Copilot provider in `src/nimble/src-tauri/src/bar/ai_usage/providers/copilot.rs`. There is no sign-in flow of Nimble's own, and Nimble stores no token.

**Network.** One GraphQL request to `https://api.github.com/graphql` covers all repositories. It runs only while a visible bar shows the widget: at the chosen interval, when the panel opens and a check is due, and on Refresh. It backs off after a 403 or 429 rate limit. Your README must include a **GraphQL query sketch** that gets every field you show in that one request, so the design is buildable. Check that each field exists in GitHub's GraphQL schema: `statusCheckRollup`, `reviewRequests`, `viewerDidAuthor`, `history(first: 10)`, `latestRelease`, `stargazerCount`, `pushedAt`, `issues(filterBy: {assignee})` and similar. Anything that would need a second request is out of scope.

**Platforms.** Windows, macOS and Linux, on bars along the top, bottom and sides.

**Out of scope:** GitHub Enterprise hosts, notifications, write actions (re-run, merge, approve), org-wide or "all my repos" views, and more than one GitHub account.

## Design rules the owner has already set

- **No coloured underlines** under capsule segments. Carry colour on the icon or a ring. Capsule text is **13 pt or more**.
- The capsule must be readable at a glance. When in doubt, show less in the capsule and more in the panel.
- Match the three themes: **Monolith**, **Ember** and **Halo** (`src/nimble/src/bar/themes/`). Show the capsule in each theme, light and dark, and the panel themed for each (`theme-panels.css`).
- The panel follows the patterns in the existing panels: AI usage (`src/nimble/src/bar/ai-usage/`), Teams (`src/nimble/src/bar/teams/`), Network and Bluetooth. Settings follow `AiUsageAccounts.tsx`.
- Pages must work on a phone, at 390 px wide. The owner reviews on a phone.
- Earlier studies show the conventions: `docs/design/customise/`, `docs/design/workspace-bar-themes/` and its `PANELS.md`.

## Deliverable

A static design study in **your own folder** in your worktree: `docs/design/github-widget/<your-model>/`.

- `index.html`: a hub that links to every page, with light and dark versions. Fixtures only: no network requests, and no external scripts or fonts beyond what the existing studies use.
- Pages that cover at least:
  1. **Capsule sheet:** every capsule state in each theme, on top, bottom and side bars, light and dark, plus the hover summary.
  2. **Panel:** three repositories with varied fixtures: one all green, one with a broken build and a review waiting, and one quiet repository with many issues. Show it in each theme.
  3. **Panel states:** no repositories, `gh` missing, signed out, rate-limited or stale, and a repository not found.
  4. **Configure:** the repository list, the **Add repository** dialog with its validation errors (bad format, not found, no access), remove with **Undo**, and **Check every**.
- `README.md`:
  - your idea in one paragraph;
  - what the capsule shows, and why;
  - the panel anatomy;
  - the GraphQL query sketch;
  - a table mapping each field you show to its GraphQL path;
  - UI text for every state, following `writing.md`;
  - open questions.

Render your pages and look at them before you finish, at desktop width and at 390 px. Save screenshots under `.playwright-mcp/` in your worktree, and never commit that folder.

## Rules

- Work only in your own worktree. Don't touch other worktrees or `/Volumes/data/dev/nimble/main`.
- Change design files only: don't change app source in `src/`.
- Commit on your branch when you're done. End commit messages with your usual attribution. Don't push and don't open a PR.
- End your turn with:
  - a short summary of the design idea;
  - the absolute path to `index.html`;
  - the absolute path to `README.md`;
  - anything you couldn't cover.
