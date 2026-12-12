// Reads and joins the reports of the desktop suite, so test-desktop.mjs can run
// failed cases once more and report those that then pass as flaky.

// The suite gives this result to every case after one that ran out of time.
const NOT_RUN = 'Not run, because an earlier case ran out of time.';
const ROW = /^\| (.+?) \| (pass|\*\*fail\*\*: .*) \| (\d+\.\d) \| (.*) \|$/;
const FAIL = '**fail**: ';

function row(line) {
  const [, name, result, seconds, screenshot] = ROW.exec(line) ?? [];
  if (!name) return undefined;
  return { name, error: result.startsWith(FAIL) ? result.slice(FAIL.length) : undefined, seconds, screenshot, line };
}

// The screenshot file a row links to, when the case has one.
function file(screenshot) {
  return /^\[(.+)\]\(\1\)$/.exec(screenshot)?.[1];
}

// The name a failed case's screenshot is kept under while the case runs again.
export function firstFailure(screenshot) {
  return `first-failure-${screenshot}`;
}

// The cases a report lists as failed or not run, in order.
export function failedCases(report) {
  return report.split('\n').map(row).filter((found) => found?.error !== undefined)
    .map(({ name, error, screenshot }) => ({ name, error, screenshot: file(screenshot) }));
}

// Joins the first report with the report of the second run of its failed
// cases. A case that passed the second time is flaky: its row says so and a
// section lists its first failure. A case that failed twice keeps its failure.
export function mergeReports(first, second) {
  const again = new Map(second.split('\n').map(row).filter(Boolean).map((found) => [found.name, found]));
  const flaky = [];
  const failed = [];
  const lines = first.trimEnd().split('\n').map((line) => {
    const before = row(line);
    if (before?.error === undefined) return line;
    const after = again.get(before.name);
    if (after?.error === undefined && after) {
      if (before.error === NOT_RUN) return after.line;
      const kept = file(before.screenshot);
      flaky.push({ name: before.name, error: before.error, screenshot: kept && firstFailure(kept) });
      return `| ${before.name} | pass on the second run | ${after.seconds} | ${after.screenshot} |`;
    }
    failed.push(before.name);
    return after?.line ?? line;
  });
  lines[0] = lines[0].replace(/^(# Desktop tests: ).*/, `$1${failed.length === 0 ? 'pass' : 'fail'}`);
  const rest = second.trimEnd().split('\n');
  const leftovers = rest.slice(rest.findLastIndex((line) => line.startsWith('| ')) + 1).join('\n').trim();
  if (again.size > 0 && leftovers) lines.push('', 'On the second run:', '', leftovers);
  if (flaky.length > 0) {
    lines.push('', '## Flaky', '', 'These cases failed, then passed when they ran again, so they did not fail the run.', '');
    lines.push('| Case | First failure | Screenshot of the failure |', '| --- | --- | --- |');
    for (const { name, error, screenshot } of flaky) {
      lines.push(`| ${name} | ${error} | ${screenshot ? `[${screenshot}](${screenshot})` : 'none'} |`);
    }
  }
  return { text: `${lines.join('\n')}\n`, flaky, failed };
}

// A GitHub warning for a flaky case. Workflow commands read % as an escape.
export function warning({ name, error }) {
  const short = error.length > 300 ? `${error.slice(0, 300)}...` : error;
  return `::warning title=Flaky desktop test::${name} failed, then passed when it ran again: ${short}`.replaceAll('%', '%25');
}
