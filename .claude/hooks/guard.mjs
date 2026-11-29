// PreToolUse hook for Bash and PowerShell.
//
// - Blocks (exit 2): `git push` to main and force pushes.
// - Asks the user first (permissionDecision "ask"): merges, destructive
//   commands, deletes of branches/repos/API resources, and shell writes to the
//   guardrail files. Matching is done anywhere in the command, in any spelling,
//   because prefix-based permission rules are easy to sidestep.
//
// Claude Code passes the tool call as JSON on stdin.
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

// Split chained commands so each one is checked on its own.
const parts = command.split(/&&|\|\||[;|\n]/).map((s) => s.trim()).filter(Boolean);
const words = (s) => s.split(/\s+/);

function block(reason) {
  console.error(`Blocked: ${reason}`);
  process.exit(2);
}

function ask(reason) {
  console.log(
    JSON.stringify({
      hookSpecificOutput: {
        hookEventName: 'PreToolUse',
        permissionDecision: 'ask',
        permissionDecisionReason: reason,
      },
    }),
  );
  process.exit(0);
}

function currentBranch() {
  try {
    return execSync('git rev-parse --abbrev-ref HEAD', { cwd, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

// ---- Blocks -----------------------------------------------------------------

for (const part of parts) {
  if (!/\bgit\b.*\bpush\b/.test(part)) continue;
  const args = words(part);
  const force = args.some(
    (a) => a === '-f' || a.startsWith('--force') || /^\+/.test(a) || /^-[a-z]*f[a-z]*$/.test(a),
  );
  if (force) block('force push. If it is really needed, ask the user to do it.');
  const refspecs = args.slice(args.indexOf('push') + 1).filter((a) => !a.startsWith('-'));
  const targetsMain = refspecs.some((r) => r === 'main' || r.endsWith(':main') || r.endsWith('/main'));
  const noRefspec = refspecs.length <= 1; // only the remote or nothing: pushes the current branch
  if (targetsMain || (noRefspec && currentBranch() === 'main')) {
    block('main is protected. Work on a branch and open a PR (see CLAUDE.md, "Workflow").');
  }
}

// ---- Asks -------------------------------------------------------------------

const GUARDED = /(^|[\s"'\/\\])(CLAUDE\.md|\.claude[\/\\]|\.github[\/\\]workflows|deny\.toml)/i;
const SHELL_WRITE =
  /(>>?|\b(Set-Content|Add-Content|Out-File|New-Item|Copy-Item|Move-Item|Rename-Item|sc|ac|tee|cp|mv|truncate|dd)\b|\bsed\b.*\s-i|\bperl\b.*\s-i)/i;

const checks = [
  [/\bgh\s+pr\s+merge\b/i, 'merging a PR (the user merges)'],
  [/\bgh\s+repo\s+(delete|edit|rename|archive)\b/i, 'changing or deleting the GitHub repo'],
  [/\bgh\s+(release|secret|variable|ruleset)\s+(delete|remove|set|edit)\b/i, 'changing GitHub releases, secrets, variables or rulesets'],
  [/\bgh\s+api\b.*(-X\s*|--method[\s=]+)(DELETE|PUT|PATCH)\b/i, 'a write or delete call to the GitHub API'],
  [/\bgit\s+reset\b.*--hard\b/i, '`git reset --hard` discards work'],
  [/\bgit\s+clean\b/i, '`git clean` deletes untracked files'],
  [/\bgit\s+(checkout|restore)\b.*(\s--\s|\s\.$|--worktree)/i, 'discarding working-tree changes'],
  [/\bgit\s+branch\b.*(\s-D\b|--delete\b.*--force|--force\b.*--delete|\s-d\b.*\s-f\b|\s-f\b.*\s-d\b)/, 'force-deleting a branch'],
  [/\bgit\s+push\b.*(--delete\b|\s-d\b|\s:[^\s]+)/, 'deleting a remote branch or tag'],
  [/\bgit\s+(tag\s+-d|stash\s+(drop|clear)|filter-branch|filter-repo|update-ref\s+-d|reflog\s+expire|gc\s+--prune)\b/i, 'rewriting or deleting git history or refs'],
  [/\brm\b(?=.*\s-(-recursive|[a-zA-Z]*[rR][a-zA-Z]*)\b)/, 'recursive delete'],
  [/\b(Remove-Item|ri|rm|del|erase|rd|rmdir)\b.*\s-(r|rec|recurse)\w*/i, 'recursive delete'],
  [/\brmdir\b|\brd\s+\/s\b/i, 'deleting a directory'],
];

for (const part of parts) {
  for (const [re, reason] of checks) {
    if (re.test(part)) ask(`Guardrail: ${reason}. Confirm with the user before running it.`);
  }
  if (GUARDED.test(part) && SHELL_WRITE.test(part)) {
    ask('Guardrail: shell write to a guardrail file (CLAUDE.md, .claude/, workflows, deny.toml). Confirm with the user.');
  }
}

process.exit(0);
