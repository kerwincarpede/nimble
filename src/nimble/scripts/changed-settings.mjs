import { existsSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const records = join(tmpdir(), 'nimble-desktop-settings-before');

// A Windows run that was stopped partway leaves a record of each system setting
// it had changed. The suite puts them back when it starts with this flag.
export function putBackSettings(runSuite, folder = records) {
  if (!existsSync(folder) || readdirSync(folder).length === 0) return;
  runSuite('--put-back-settings');
}
