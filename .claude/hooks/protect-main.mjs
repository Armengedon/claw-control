// PreToolUse hook: blocks `git push` to main and force pushes.
// Claude Code passes the tool call JSON on stdin; exiting with code 2 blocks it.
import { execSync } from 'node:child_process';

let input = '';
for await (const chunk of process.stdin) input += chunk;

let command = '';
let cwd = process.cwd();
try {
  const data = JSON.parse(input);
  command = data?.tool_input?.command ?? '';
  cwd = data?.cwd ?? cwd;
} catch {
  process.exit(0); // unexpected input: do not block
}

// Check every `git push` in the command (there may be several chained).
const pushes = command.match(/\bgit\b[^;&|\n]*?\bpush\b[^;&|\n]*/g) ?? [];

function currentBranch() {
  try {
    return execSync('git rev-parse --abbrev-ref HEAD', { cwd, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

for (const push of pushes) {
  const args = push.split(/\s+/);
  const force = args.some((a) => a === '-f' || a.startsWith('--force') || /^\+/.test(a) || /^-[a-z]*f/.test(a));
  if (force) {
    console.error('Blocked: force push. If it is really needed, ask the user to do it.');
    process.exit(2);
  }
  const refspecs = args.slice(args.indexOf('push') + 1).filter((a) => !a.startsWith('-'));
  const targetsMain = refspecs.some((r) => r === 'main' || r.endsWith(':main') || r.endsWith('/main'));
  const noRefspec = refspecs.length <= 1; // only the remote or nothing: pushes the current branch
  if (targetsMain || (noRefspec && currentBranch() === 'main')) {
    console.error('Blocked: main is protected. Work on a branch and open a PR (see CLAUDE.md, "Workflow").');
    process.exit(2);
  }
}
process.exit(0);
