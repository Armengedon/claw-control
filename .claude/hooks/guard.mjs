// PreToolUse hook for Bash and PowerShell.
//
// - Blocks (exit 2): pushes that update `main`, force pushes, `--all`/`--mirror`.
// - Asks the user first (permissionDecision "ask"): merges, destructive
//   commands, deletes of branches/tags/repos, GitHub API writes, and shell
//   writes or deletes of the guardrail files.
//
// The command is parsed (quotes, separators, redirects) so each sub-command's
// real arguments are checked, not raw text. This is a best-effort check on the
// command text, not a sandbox.
//
// Claude Code passes the tool call as JSON on stdin.
import { execFileSync } from 'node:child_process';

// ---- Parsing ----------------------------------------------------------------

/** Split a command line into sub-commands, each a list of unquoted tokens. */
export function parse(line) {
  const commands = [];
  let tokens = [];
  let tok = null; // current token, null if none
  let quote = null;
  const endTok = () => {
    if (tok !== null) tokens.push(tok);
    tok = null;
  };
  const endCmd = () => {
    endTok();
    if (tokens.length) commands.push(tokens);
    tokens = [];
  };
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === quote) quote = null;
      else tok += c;
      continue;
    }
    if (c === '"' || c === "'") {
      quote = c;
      tok ??= '';
      continue;
    }
    if (c === '&' && line[i + 1] === '&') { endCmd(); i++; continue; }
    if (c === '|' || c === ';' || c === '\n' || c === '\r') {
      if (c === '|' && line[i + 1] === '|') i++;
      endCmd();
      continue;
    }
    if (/\s/.test(c)) { endTok(); continue; }
    tok = (tok ?? '') + c;
  }
  endCmd();
  return commands;
}

const GUARDED = /(^|[\/\\])(CLAUDE\.md$|\.claude([\/\\]|$)|\.github[\/\\]workflows([\/\\]|$)|deny\.toml$)/i;
const isGuarded = (p) => GUARDED.test(p.replace(/^\.[\/\\]/, ''));

/** Redirect targets (`> f`, `>>f`, `2> f`), ignoring `2>&1` and `> $null`/`/dev/null`. */
function redirectTargets(tokens) {
  const out = [];
  tokens.forEach((t, i) => {
    const m = t.match(/^\d?>>?(.*)$/) ?? t.match(/^[^>]*[^\d>]>>?(.+)$/);
    if (!m) return;
    const target = m[1] || tokens[i + 1] || '';
    if (/^&\d$/.test(target) || /^\$null$/i.test(target) || target === '/dev/null') return;
    out.push(target);
  });
  return out;
}

// ---- Decisions --------------------------------------------------------------

function currentBranch(cwd) {
  try {
    return execFileSync('git', ['rev-parse', '--abbrev-ref', 'HEAD'], { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return '';
  }
}

function isRef(cwd, name) {
  try {
    execFileSync('git', ['rev-parse', '--verify', '--quiet', name], { cwd, stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

/** Returns the git subcommand and its arguments, skipping global options. */
function gitArgs(tokens) {
  let i = tokens.findIndex((t) => /(^|[\/\\])git(\.exe)?$/i.test(t));
  if (i < 0) return null;
  i++;
  while (i < tokens.length && tokens[i].startsWith('-')) {
    if (['-C', '-c', '--git-dir', '--work-tree', '--namespace'].includes(tokens[i])) i++;
    i++;
  }
  return i < tokens.length ? { sub: tokens[i], args: tokens.slice(i + 1) } : null;
}

const hasFlag = (args, ...names) => args.some((a) => names.includes(a));
const shortFlag = (args, letter) => args.some((a) => new RegExp(`^-[a-zA-Z]*${letter}[a-zA-Z]*$`).test(a));

/** @returns {{block?: string, ask?: string}} */
export function decide(tokens, cwd) {
  const cmd = tokens[0]?.toLowerCase() ?? '';
  const git = gitArgs(tokens);

  if (git?.sub === 'push') {
    const a = git.args;
    if (hasFlag(a, '--mirror', '--all') || a.some((x) => x.startsWith('--force')) || shortFlag(a, 'f') || a.some((x) => x.startsWith('+'))) {
      return { block: 'force push, --all or --mirror. If it is really needed, ask the user to do it.' };
    }
    const positional = a.filter((x) => !x.startsWith('-'));
    const refspecs = positional.slice(1); // first one is the remote
    const onMain = () => currentBranch(cwd) === 'main';
    const updatesMain = refspecs.some((r) => {
      const [src, dst] = r.includes(':') ? r.split(':') : [r, r];
      const d = dst.replace(/^refs\/heads\//, '');
      if (d === 'main') return true;
      return (d === 'HEAD' || d === '@' || src === 'HEAD' || src === '@') && !r.includes(':') && onMain();
    });
    if (updatesMain || (refspecs.length === 0 && onMain())) {
      return { block: 'main is protected. Work on a branch and open a PR (see CLAUDE.md, "Workflow").' };
    }
    if (hasFlag(a, '--delete', '-d') || refspecs.some((r) => r.startsWith(':'))) {
      return { ask: 'deleting a remote branch or tag' };
    }
  }

  if (git) {
    const { sub, args } = git;
    if (sub === 'reset' && hasFlag(args, '--hard', '--merge', '--keep')) return { ask: '`git reset --hard` discards work' };
    if (sub === 'clean') return { ask: '`git clean` deletes untracked files' };
    if (sub === 'restore' && !(hasFlag(args, '--staged', '-S') && !hasFlag(args, '--worktree', '-W'))) {
      return { ask: '`git restore` discards working-tree changes' };
    }
    if (sub === 'switch' && (hasFlag(args, '--discard-changes', '--force') || shortFlag(args, 'f'))) {
      return { ask: 'switching branches and discarding changes' };
    }
    if (sub === 'checkout') {
      if (hasFlag(args, '--force', '--', '.') || shortFlag(args, 'f')) return { ask: 'checkout that discards changes' };
      const creates = hasFlag(args, '-b', '-B', '--orphan');
      const paths = args.filter((x) => !x.startsWith('-'));
      if (!creates && paths.some((p) => !isRef(cwd, p))) return { ask: 'checkout of a path discards its changes' };
    }
    if (sub === 'branch' && (hasFlag(args, '-D') || (hasFlag(args, '--delete', '-d') && (hasFlag(args, '--force') || shortFlag(args, 'f'))))) {
      return { ask: 'force-deleting a branch' };
    }
    if (sub === 'tag' && hasFlag(args, '-d', '--delete')) return { ask: 'deleting a tag' };
    if (sub === 'stash' && ['drop', 'clear'].includes(args[0])) return { ask: 'deleting stashed work' };
    if (['filter-branch', 'filter-repo', 'replace'].includes(sub)) return { ask: 'rewriting git history' };
    if (sub === 'update-ref' && hasFlag(args, '-d')) return { ask: 'deleting a git ref' };
    if (sub === 'reflog' && args[0] === 'expire') return { ask: 'expiring the reflog' };
    if (sub === 'gc' && args.some((x) => x.startsWith('--prune'))) return { ask: 'pruning git objects' };
    if (sub === 'rm' && args.some(isGuarded)) return { ask: 'deleting a guardrail file' };
    if (sub === 'mv' && args.some(isGuarded)) return { ask: 'moving a guardrail file' };
  }

  if (/(^|[\/\\])gh(\.exe)?$/i.test(tokens[0] ?? '')) {
    const [group, action] = tokens.slice(1);
    if (group === 'pr' && ['merge', 'review'].includes(action)) {
      if (action === 'merge' || hasFlag(tokens, '--approve', '-a')) return { ask: 'merging or approving a PR (the user merges)' };
    }
    if (group === 'repo' && ['delete', 'edit', 'rename', 'archive', 'unarchive'].includes(action)) return { ask: 'changing or deleting the GitHub repo' };
    if (['release', 'secret', 'variable', 'ruleset', 'label', 'workflow'].includes(group) && ['delete', 'remove', 'set', 'edit', 'disable', 'enable'].includes(action)) {
      return { ask: `changing GitHub ${group}s` };
    }
    if (group === 'api') {
      const i = tokens.findIndex((t) => t === '-X' || t === '--method' || /^(-X|--method=)/.test(t));
      const method = i < 0 ? '' : (tokens[i].replace(/^(-X|--method=?)/, '') || tokens[i + 1] || '').toUpperCase();
      const hasFields = tokens.some((t) => /^(-f|-F|--field|--raw-field|--input)(=|$)/.test(t) || /^-[fF]./.test(t));
      const mutation = tokens.includes('graphql') && tokens.some((t) => /\bmutation\b/i.test(t));
      if ((method && method !== 'GET') || (!method && hasFields) || mutation) return { ask: 'a write to the GitHub API' };
    }
  }

  const deleters = ['rm', 'del', 'erase', 'ri', 'rd', 'rmdir', 'remove-item', 'unlink', 'clear-content', 'clc', 'shred'];
  const args = tokens.slice(1);
  if (deleters.includes(cmd)) {
    if (args.some(isGuarded)) return { ask: 'deleting a guardrail file' };
    const recursive = args.some((x) => x === '--recursive' || /^-[a-zA-Z]*[rR][a-zA-Z]*$/.test(x) || /^-rec/i.test(x)) || ['rd', 'rmdir'].includes(cmd);
    if (recursive) return { ask: 'recursive delete' };
  }

  const writers = ['set-content', 'sc', 'add-content', 'ac', 'out-file', 'new-item', 'ni', 'copy-item', 'cp', 'copy', 'cpi', 'move-item', 'mv', 'move', 'mi', 'rename-item', 'ren', 'rni', 'tee', 'tee-object', 'truncate', 'dd'];
  if (writers.includes(cmd) && args.some(isGuarded)) return { ask: 'shell write to a guardrail file' };
  if (['sed', 'perl'].includes(cmd) && args.some((x) => /^-[a-zA-Z]*i/.test(x)) && args.some(isGuarded)) {
    return { ask: 'in-place edit of a guardrail file' };
  }
  if (redirectTargets(tokens).some(isGuarded)) return { ask: 'redirecting output into a guardrail file' };

  return {};
}

// ---- Main -------------------------------------------------------------------

async function main() {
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
  for (const tokens of parse(command)) {
    const d = decide(tokens, cwd);
    if (d.block) {
      console.error(`Blocked: ${d.block}`);
      process.exit(2);
    }
    if (d.ask) {
      console.log(JSON.stringify({
        hookSpecificOutput: {
          hookEventName: 'PreToolUse',
          permissionDecision: 'ask',
          permissionDecisionReason: `Guardrail: ${d.ask}. Confirm with the user before running it.`,
        },
      }));
      process.exit(0);
    }
  }
  process.exit(0);
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replace(/\\/g, '/').split('/').pop())) {
  await main();
}
