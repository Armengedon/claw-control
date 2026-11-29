// Tests for guard.mjs. Run: node .claude/hooks/guard.test.mjs
// Each case: [command, expected] where expected is "block", "ask" or "allow".
import { spawnSync, execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const hook = path.join(here, 'guard.mjs');
const branch = execSync('git rev-parse --abbrev-ref HEAD', { encoding: 'utf8' }).trim();

const cases = [
  // blocks
  ['git push origin main', 'block'],
  ['git push origin HEAD:main', 'block'],
  ['git push -f', 'block'],
  ['git push --force-with-lease origin feat/x', 'block'],
  ['git push origin +feat/x', 'block'],
  ['git status && git push -u origin main', 'block'],
  // asks
  ['gh pr merge 7 --squash', 'ask'],
  ['gh repo delete Armengedon/x --yes', 'ask'],
  ['gh repo edit --visibility private', 'ask'],
  ['gh api repos/o/r/git/refs/heads/x -X DELETE', 'ask'],
  ['gh api -XDELETE repos/o/r/releases/1', 'ask'],
  ['gh api --method=delete repos/o/r', 'ask'],
  ['gh api -X PUT repos/o/r/branches/main/protection --input p.json', 'ask'],
  ['git reset --hard origin/main', 'ask'],
  ['git clean -fdx', 'ask'],
  ['git checkout -- .', 'ask'],
  ['git branch -D feat/x', 'ask'],
  ['git branch --delete --force feat/x', 'ask'],
  ['git branch -d -f feat/x', 'ask'],
  ['git push origin --delete feat/x', 'ask'],
  ['git push origin :feat/x', 'ask'],
  ['git stash drop', 'ask'],
  ['rm -rf target', 'ask'],
  ['rm -fr target', 'ask'],
  ['rm -r -f target', 'ask'],
  ['rm --recursive --force target', 'ask'],
  ['Remove-Item -Recurse -Force target', 'ask'],
  ['rm -r -fo target', 'ask'],
  ['del -Recurse target', 'ask'],
  ['ri -rec target', 'ask'],
  ['rmdir target', 'ask'],
  ['Set-Content CLAUDE.md "x"', 'ask'],
  ['echo x >> deny.toml', 'ask'],
  ["sed -i 's/a/b/' .github/workflows/ci.yml", 'ask'],
  ['Copy-Item x .claude/settings.json', 'ask'],
  // allows
  ['git push -u origin feat/x', 'allow'],
  ['git branch -d feat/x', 'allow'],
  ['git checkout -b feat/x', 'allow'],
  ['gh pr view 7', 'allow'],
  ['gh api repos/o/r/pulls/7', 'allow'],
  ['cargo test --workspace', 'allow'],
  ['rm target/debug/x.pdb', 'allow'],
  ['cat CLAUDE.md', 'allow'],
  ['grep -n deny deny.toml', 'allow'],
  ['git diff -- .claude/settings.json', 'allow'],
];

let failed = 0;
for (const [cmd, expected] of cases) {
  const r = spawnSync('node', [hook], {
    input: JSON.stringify({ cwd: process.cwd(), tool_input: { command: cmd } }),
    encoding: 'utf8',
  });
  const got = r.status === 2 ? 'block' : r.stdout.includes('"ask"') ? 'ask' : 'allow';
  if (got !== expected) {
    failed++;
    console.log(`FAIL  expected ${expected}, got ${got}: ${cmd}`);
  }
}
// `git push` with no refspec depends on the current branch.
const bare = spawnSync('node', [hook], {
  input: JSON.stringify({ cwd: process.cwd(), tool_input: { command: 'git push' } }),
  encoding: 'utf8',
});
const bareExpected = branch === 'main' ? 2 : 0;
if (bare.status !== bareExpected) {
  failed++;
  console.log(`FAIL  bare "git push" on ${branch}: exit ${bare.status}`);
}

console.log(failed ? `${failed} failed of ${cases.length + 1}` : `all ${cases.length + 1} passed`);
process.exit(failed ? 1 : 0);
