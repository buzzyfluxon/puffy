import changelogMarkdown from '../../../CHANGELOG.md?raw';
import { parseChangelog } from '../lib/changelog';
import type { Release } from '../lib/changelog';

export const CHANGELOG: Release[] = parseChangelog(changelogMarkdown);
