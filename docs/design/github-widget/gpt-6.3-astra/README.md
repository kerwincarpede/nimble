# GitHub on the Workspace bar

Open the [light study](index.html) or [dark study](index.dark.html) from disk. Select a theme, hover over the GitHub mark or try the settings. All readings, checks and changes are local examples. Only following a link to GitHub or GitHub CLI leaves the study. Sample repositories and pull request numbers may have no live counterpart.

## Idea

A broken build and a request for your time are different things. The mark tells you whether the default branches are healthy. The number tells you how many pull requests need you. In the example, two reviews and one failing pull request of yours make **Needs you · 3**. Each has a numbered link with its own check result, so you can go straight to the failure. Even 327 open issues on a quiet project leave the capsule alone.

## Capsule

[Compare the states](capsule.html) in Monolith, Ember and Halo. Switch between **Top**, **Bottom**, **Left** and **Right**. **Dark** and **Light** keep the selection.

- Start hidden in every theme. In **Workspace bar**, choose **Arrange…** beside **Widgets**, show **GitHub**, then choose **Configure…**.
- Use the worst current default-branch result across accessible repositories. A failure wins over a running build. Red means failed, amber means running and normal ink means clear. A missing rollup has no vote. Its summary says **No checks**.
- Count distinct open pull requests with a direct review request for you or with you as author and a failed rollup. Include your failing drafts. Omit zero. Keep the number in normal ink at 13 pt. Stack it below the mark on a side bar.
- Put a small plus, terminal, clock or warning on the mark for setup, CLI trouble, saved results or lost access. Keep the last known colour and count during a temporary outage. Drop an inaccessible repository from both calculations. Sign-out clears personal results.
- Hover or focus for the short summary. In the study the sheet pins it open for comparison. On the hub, press the capsule to switch between the summary and full panel. The app would open the panel on activation. Windows, macOS and Linux use the same arrangement.

## Panel

[Compare the panels](panel.html). Change the first build between **Broken**, **Building** and **Passed**. The other two repositories stay put.

1. The header repeats **Needs you** and shows when the last check succeeded. **Refresh** checks every repository together.
2. Each card starts with the owner, repository and last push. The name opens the repository. The branch opens its commits. Ten pips run from oldest to newest, with a taller pip for failure and stripes for running. Each links to its commit. Short histories leave empty slots on the left. The result opens Actions and the failing workflow opens its run.
3. The two columns show open pull requests and issues. **Drafts** and **Assigned to you** sit under their totals. Each count opens its filtered list. Last push helps explain a quiet card. Stars and releases would take space from the review links.
4. **Review requested** and **Yours** appear only when populated. Their labels open filtered lists. Each numbered link opens the pull request and names its check state on hover and focus. The groups can overlap with **Drafts**. Wrap long lists and scroll the panel body at the screen edge. Keep repository order stable.
5. Monolith uses the glass panel with a dark or light collar and outlined cards. Ember uses the slanted title tab, warm header wash and slanted pips. Halo uses the floating panel with a two-colour rim and rounded pips. No animation runs at rest.

[Panel states](states.html) keep useful readings visible. [Configure](configure.html) has working examples of paste, validation, reordering, removal, **Undo** and the interval menu. Add accepts an owner and name or takes the first two path components of a github.com repository URL. Reject other hosts and duplicates. Check once on add, restore the original position on **Undo** and keep the chosen interval when the list changes.

## One request

Use the GitHub CLI sign-in as in the Copilot provider. Read `gh auth token --hostname github.com` into memory for the request. Never store it. The local CLI setting `gh config get user --host github.com` supplies the login for the assignee filter. A GraphQL result cannot be passed to a sibling field in the same operation. Verify the login against `viewer.login`. With no local login, omit the filtered field on the first check, save the returned login for the next scheduled check and show a dash in the meantime. Discard mismatched personal counts if the CLI account changes.

Generate one repository alias per saved pair, with owner and name as variables in the app. POST once to `https://api.github.com/graphql`. The add check can use the same operation with one alias. Periodic checks run only while a visible bar shows GitHub. Opening the panel checks only when due. **Refresh** requests a check immediately unless waiting after a rate limit. Honour the server’s retry or reset time after a rate-limited 403 or 429, and back off on repeated limits. Keep other aliases when one returns an error. No pagination, background discovery or extra workflow calls.

### GraphQL query sketch

Validated with GraphQL.js against the [GitHub public schema](https://docs.github.com/en/graphql/overview/public-schema). The example uses literal names for readability. The study makes no API calls.

```graphql
query Bar($login: String!) {
  viewer { login }
  r0: repository(owner: "kerwincarpede", name: "nimble") { ...Card }
  r1: repository(owner: "northwind", name: "relay") { ...Card }
  r2: repository(owner: "northwind", name: "atlas") { ...Card }
}
fragment Card on Repository {
  nameWithOwner
  url
  pushedAt
  defaultBranchRef {
    name
    target {
      ... on Commit {
        history(first: 10) {
          nodes {
            oid
            url
            statusCheckRollup {
              state
              contexts(first: 30) {
                pageInfo { hasNextPage }
                nodes {
                  ... on CheckRun {
                    name conclusion completedAt url
                    checkSuite { workflowRun { url workflow { name } } }
                  }
                  ... on StatusContext { context state createdAt targetUrl }
                }
              }
            }
          }
        }
      }
    }
  }
  pullRequests(states: [OPEN], first: 100, orderBy: {field: UPDATED_AT, direction: DESC}) {
    totalCount
    pageInfo { hasNextPage }
    nodes {
      number url isDraft viewerDidAuthor
      statusCheckRollup { state }
      reviewRequests(first: 20) {
        pageInfo { hasNextPage }
        nodes { requestedReviewer { ... on User { login } } }
      }
    }
  }
  issues(states: [OPEN], first: 1) { totalCount }
  mine: issues(states: [OPEN], first: 1, filterBy: {assignee: $login}) { totalCount }
}
```

### Field map

Paths start at the repository alias unless otherwise marked. **Commit** means `defaultBranchRef.target.history.nodes[]`, **context** means `Commit.statusCheckRollup.contexts.nodes[]`, and **PR** means `pullRequests.nodes[]`.

| Display | Source or calculation |
| --- | --- |
| Sign-in and reviewer identity | Root `viewer.login` |
| Repository name and destination | `nameWithOwner`, `url` |
| Pushed 12 min ago | Local clock minus `pushedAt` |
| Branch and commits page | `defaultBranchRef.name` and `url` |
| Pips, label and commit destination | Commit `oid`, `url`, `statusCheckRollup.state`. Reverse the returned order for display. |
| Mark colour and build summary | First commit’s `statusCheckRollup.state` in each alias, before reversing |
| Broken for 2 h | Failure times from context `CheckRun.completedAt` or `StatusContext.createdAt`, using the rule below |
| Main build and link | Failing context `CheckRun.conclusion`, `checkSuite.workflowRun.workflow.name` and `checkSuite.workflowRun.url`. Fall back to `CheckRun.name` and `url` or `StatusContext.state`, `context` and `targetUrl`. |
| Pull requests and drafts | `pullRequests.totalCount` and count of PRs with `isDraft` |
| Review requested | PR `reviewRequests.nodes[].requestedReviewer` of type `User` whose `login` matches the viewer |
| Yours | PR `viewerDidAuthor` |
| Number, check and destination | PR `number`, `statusCheckRollup.state`, `url` |
| Needs you | Union of requested PRs and failing authored PRs keyed by `nameWithOwner` and PR `number` |
| Issues and Assigned to you | `issues.totalCount` and `mine.totalCount` |
| Filtered destinations | Repository `url` plus the pulls or issues route and corresponding open, draft, author, review or assignee filters |
| Partial data | Connection `pageInfo.hasNextPage`, null alias and response errors by path |
| Checked 3 min ago, retry time, CLI and configuration | Local success time, response headers, CLI result and local settings |

Map `SUCCESS` to passed, `PENDING` and `EXPECTED` to running, `FAILURE` and `ERROR` to failed. Keep a null rollup distinct. For **Broken for**, walk the uninterrupted failing commits backwards from the head. Use the earliest failure completion on the oldest commit in that run. If the run reaches the ten-commit boundary, say **Broken for at least 2 h**. If timing is ambiguous, use **Build failed**. Prefer a failed Actions run on the head, then a named check. When GitHub omits these details, link to Actions. The mockup uses branch-relative links for sample commits and the workflow page for its fictional run.

Respect [GitHub’s query limits](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api). The sketch bounds each repository at 100 open PRs, 20 review requests per PR and 30 contexts per commit. Totals and rollup states remain available beyond those windows. If PRs or reviewers are truncated, flag **Some pull requests are missing** and show a lower bound such as **3+** in the panel. Suppress the capsule number and use the warning badge until the count is reliable. Truncated contexts can hide a workflow or time, so use the generic failure label when needed.

## UI text

| State | Text and actions |
| --- | --- |
| Passing, nothing pending | **Nothing needs you** · **Passed** |
| Reviews only | **Needs you · 3** · **Passed · 3 reviews** |
| Building | **Building · 1 review** · **Running** |
| Failing with requests | **Broken for 2 h · 2 reviews · 1 failing PR** · **Main build** |
| Failing without requests | **Nothing needs you** · **Broken for 2 h** |
| No repositories | **No repositories yet** — Add a repository to see its builds, pull requests and issues. **Configure…** |
| CLI missing | **Install GitHub CLI** — Install GitHub CLI, then run `gh auth login`. **Get GitHub CLI** · **Refresh** |
| Signed out | **Sign in to GitHub** — Run `gh auth login` to sign in to GitHub. **Refresh** |
| Retry still blocked | **Still unavailable** |
| Waiting | **Last count · 3** — GitHub paused checks. Trying again in 12 min. Showing saved results. **Refresh** is disabled. |
| Stale | **Last count · 3** — Couldn’t reach GitHub. Showing saved results. **Checked 38 min ago** · **Refresh** |
| Recovered | **Checked just now** |
| Repository unavailable | **Unavailable** — We couldn’t find this repository. It may be private or you may have lost access. **Configure…** |
| Signed in | Using the GitHub CLI sign-in for @kerwincarpede |
| Interval | **Check every** — Only while a bar shows GitHub. Choose 1, 2, 5, 10, 15 or 30 minutes. Start at 5 minutes. |
| Add | **Add repository** · **Repository** — Enter owner/name or paste a github.com URL. Nimble checks the repository once when you add it. **Cancel** · **Add repository** |
| Bad format | Use a name like northwind/lens or a link to a repository on github.com. |
| Not found or hidden | We couldn’t find this repository. Check the spelling and your access. |
| Explicit permission error | You don’t have access to this repository. Ask its owner for access. |
| Duplicate | You’ve already added this repository. |
| Removed | Removed northwind/atlas. **Undo** |

## Open questions

- Should a team review request count when GitHub has not asked you directly? This study counts direct requests only.
- For very busy repositories, would you prefer the partial-data warning or a switch to search-based counts with potentially different freshness?
- Should a failure duration follow the current failing run of commits or the time Nimble first saw the failure? Re-runs can change the available timestamps.

The local fonts and icons are covered by [Instrument Sans](Instrument-Sans-LICENSE), [Geist](Geist-LICENSE), [Geist Mono](Geist-Mono-LICENSE) and [Octicons](Octicons-LICENSE).
