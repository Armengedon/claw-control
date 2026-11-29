// Hook PreToolUse: bloquea `git push` a main y los push forzados.
// Claude Code pasa el JSON de la llamada por stdin; salir con código 2 la bloquea.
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
  process.exit(0); // entrada inesperada: no bloquear
}

// Revisa cada `git push` del comando (puede haber varios encadenados).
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
    console.error('Bloqueado: push forzado. Si de verdad hace falta, pídeselo al usuario y que lo haga él.');
    process.exit(2);
  }
  const refspecs = args.slice(args.indexOf('push') + 1).filter((a) => !a.startsWith('-'));
  const targetsMain = refspecs.some((r) => r === 'main' || r.endsWith(':main') || r.endsWith('/main'));
  const noRefspec = refspecs.length <= 1; // solo el remoto o nada: empuja la rama actual
  if (targetsMain || (noRefspec && currentBranch() === 'main')) {
    console.error('Bloqueado: main está protegida. Trabaja en una rama y abre un PR (ver CLAUDE.md, «Flujo de trabajo»).');
    process.exit(2);
  }
}
process.exit(0);
