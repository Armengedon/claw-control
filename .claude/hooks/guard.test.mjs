// Tests for guard.mjs. Run: node .claude/hooks/guard.test.mjs
// Runs the real hook (stdin JSON in, exit code / stdout out) against a
// throwaway git repo, so branch-dependent cases are deterministic.
import { spawnSync, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const hook = path.join(path.dirname(fileURLToPath(import.meta.url)), 'guard.mjs');

const repo = mkdtempSync(path.join(tmpdir(), 'guard-test-'));
const git = (...a) => execFileSync('git', a, { cwd: repo, stdio: 'ignore' });
git('init', '-q', '-b', 'main');
git('-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-q', '--allow-empty', '-m', 'init');
git('branch', 'feat/x');

function run(cmd) {
  const r = spawnSync('node', [hook], {
    input: JSON.stringify({ cwd: repo, tool_input: { command: cmd } }),
    encoding: 'utf8',
  });
  return r.status === 2 ? 'block' : r.stdout.includes('"ask"') ? 'ask' : 'allow';
}

// [branch to be on, command, expected]
const cases = [
  // ---- blocks
  ['feat/x', 'git push origin main', 'block'],
  ['feat/x', 'git push origin HEAD:main', 'block'],
  ['feat/x', 'git push origin feat/x:refs/heads/main', 'block'],
  ['feat/x', 'git push -f', 'block'],
  ['feat/x', 'git push --force-with-lease origin feat/x', 'block'],
  ['feat/x', 'git push origin +feat/x', 'block'],
  ['feat/x', 'git push --all', 'block'],
  ['feat/x', 'git push --mirror origin', 'block'],
  ['feat/x', 'git status && git push -u origin main', 'block'],
  ['main', 'git push', 'block'],
  ['main', 'git push origin', 'block'],
  ['main', 'git push origin HEAD', 'block'],
  ['main', 'git -C . push origin @', 'block'],
  // ---- asks
  ['feat/x', 'gh pr merge 7 --squash', 'ask'],
  ['feat/x', 'gh pr review 7 --approve', 'ask'],
  ['feat/x', 'gh repo delete Armengedon/x --yes', 'ask'],
  ['feat/x', 'gh repo edit --visibility private', 'ask'],
  ['feat/x', 'gh api repos/o/r/git/refs/heads/x -X DELETE', 'ask'],
  ['feat/x', 'gh api -XDELETE repos/o/r/releases/1', 'ask'],
  ['feat/x', 'gh api --method=delete repos/o/r', 'ask'],
  ['feat/x', 'gh api -X POST repos/o/r/merges -f base=main -f head=x', 'ask'],
  ['feat/x', 'gh api repos/o/r/git/refs -f ref=refs/heads/y -f sha=abc', 'ask'],
  ['feat/x', 'gh api -X PUT repos/o/r/branches/main/protection --input p.json', 'ask'],
  ['feat/x', `gh api graphql -f query='mutation { mergePullRequest(input: {}) { clientMutationId } }'`, 'ask'],
  ['feat/x', 'git reset --hard origin/main', 'ask'],
  ['feat/x', 'git clean -fdx', 'ask'],
  ['feat/x', 'git checkout -- .', 'ask'],
  ['feat/x', 'git checkout -f main', 'ask'],
  ['feat/x', 'git checkout src/main.rs', 'ask'],
  ['feat/x', 'git restore src/main.rs', 'ask'],
  ['feat/x', 'git restore --staged --worktree src/main.rs', 'ask'],
  ['feat/x', 'git switch --discard-changes main', 'ask'],
  ['feat/x', 'git switch -f main', 'ask'],
  ['feat/x', 'git branch -D feat/x', 'ask'],
  ['feat/x', 'git branch --delete --force feat/x', 'ask'],
  ['feat/x', 'git branch -d -f feat/x', 'ask'],
  ['feat/x', 'git push origin --delete feat/x', 'ask'],
  ['feat/x', 'git push origin :feat/x', 'ask'],
  ['feat/x', 'git stash drop', 'ask'],
  ['feat/x', 'rm -rf target', 'ask'],
  ['feat/x', 'rm -fr target', 'ask'],
  ['feat/x', 'rm -r -f target', 'ask'],
  ['feat/x', 'rm --recursive --force target', 'ask'],
  ['feat/x', 'Remove-Item -Recurse -Force target', 'ask'],
  ['feat/x', 'rm -r -fo target', 'ask'],
  ['feat/x', 'del -Recurse target', 'ask'],
  ['feat/x', 'ri -rec target', 'ask'],
  ['feat/x', 'rmdir target', 'ask'],
  ['feat/x', 'rm .claude/hooks/guard.mjs', 'ask'],
  ['feat/x', 'Remove-Item .claude/settings.json', 'ask'],
  ['feat/x', 'git rm deny.toml', 'ask'],
  ['feat/x', 'Clear-Content CLAUDE.md', 'ask'],
  ['feat/x', 'Set-Content "CLAUDE.md" "x"', 'ask'],
  ['feat/x', 'echo x >> deny.toml', 'ask'],
  ['feat/x', 'echo x >.github/workflows/ci.yml', 'ask'],
  ['feat/x', "sed -i 's/a/b/' .github/workflows/ci.yml", 'ask'],
  ['feat/x', 'Copy-Item x .claude/settings.json', 'ask'],
  // ---- allows
  ['feat/x', 'git push -u origin feat/x', 'allow'],
  ['feat/x', 'git push origin HEAD', 'allow'],
  ['feat/x', 'git push', 'allow'],
  ['feat/x', 'git push -u origin feat/main-menu', 'allow'],
  ['feat/x', 'git commit -m "Block push to main and --force pushes"', 'allow'],
  ['feat/x', 'git commit -m "a | b ; git push origin main"', 'allow'],
  ['feat/x', 'git branch -d feat/x', 'allow'],
  ['feat/x', 'git checkout -b feat/y', 'allow'],
  ['feat/x', 'git checkout main', 'allow'],
  ['feat/x', 'git switch main', 'allow'],
  ['feat/x', 'git restore --staged src/main.rs', 'allow'],
  ['feat/x', 'gh pr view 7', 'allow'],
  ['feat/x', 'gh pr create --title "x" --body "| a | b |"', 'allow'],
  ['feat/x', 'gh api repos/o/r/pulls/7', 'allow'],
  ['feat/x', 'gh api graphql -f query="query { viewer { login } }"', 'ask'],
  ['feat/x', 'cargo test --workspace', 'allow'],
  ['feat/x', 'rm target/debug/x.pdb', 'allow'],
  ['feat/x', 'cat CLAUDE.md', 'allow'],
  ['feat/x', 'cat CLAUDE.md > out.txt', 'allow'],
  ['feat/x', 'node .claude/hooks/guard.test.mjs 2>&1', 'allow'],
  ['feat/x', 'cargo build 2>$null', 'allow'],
  ['feat/x', 'grep -n deny deny.toml', 'allow'],
  ['feat/x', 'git diff -- .claude/settings.json', 'allow'],
];

let failed = 0;
try {
  for (const [branch, cmd, expected] of cases) {
    git('checkout', '-q', branch);
    const got = run(cmd);
    if (got !== expected) {
      failed++;
      console.log(`FAIL  [on ${branch}] expected ${expected}, got ${got}: ${cmd}`);
    }
  }
} finally {
  rmSync(repo, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed of ${cases.length}` : `all ${cases.length} passed`);
process.exit(failed ? 1 : 0);
