// The test server for the family apps' own Household checks, which start it from a checkout of this repo:
//
//   PLENTY_TEST_FIXTURES=1 node test/blackbox/start-node.mjs [port]     prints "listening <url>" when ready
//
// Until 0.35.0 this started the old Node server (src/). Plenty Connect 0.35.0 took the Node server off main, so this
// now starts the Rust server's test mode (`plenty-connect test-server`, the server that ships), with the same
// /__test/ fixtures (test/blackbox/README.md), so every app's Household check keeps working unchanged:
//   - the server built in this checkout (server/target/debug/plenty-connect) when there is one;
//   - otherwise the family checks' test server image (PLENTY_CONNECT_IMAGE, ghcr.io/plentysoftware/plenty-connect:fixtures
//     by default: the latest release built with its fixtures, tools/fixtures.Dockerfile), its server copied out with
//     Docker and run here (the test switch is never allowed inside a container). Since 0.36.0 (PLENTY-04) the release
//     image (:latest) has no test server at all ("This build has no test server"), so it can't be used here.
// The name stays for the apps that call it. Never in the Docker image (test/ isn't copied).

import { spawn, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

if (!/^(1|true|yes)$/i.test(String(process.env.PLENTY_TEST_FIXTURES ?? '').trim())) {
  console.error('Start this with PLENTY_TEST_FIXTURES=1: it is the black-box tests\' server, never a real one.');
  process.exit(78);
}

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../..');
const port = process.argv[2] ?? '18990';

function serverBinary() {
  const built = join(ROOT, 'server/target/debug/plenty-connect');
  if (existsSync(built)) return built;
  const image = process.env.PLENTY_CONNECT_IMAGE || 'ghcr.io/plentysoftware/plenty-connect:fixtures';
  const dir = mkdtempSync(join(tmpdir(), 'plenty-connect-bin-'));
  const out = join(dir, 'plenty-connect');
  execFileSync('docker', ['pull', '-q', image], { stdio: ['ignore', 'ignore', 'inherit'] });
  const id = execFileSync('docker', ['create', image]).toString().trim();
  try {
    execFileSync('docker', ['cp', `${id}:/app/plenty-connect`, out], { stdio: ['ignore', 'ignore', 'inherit'] });
  } finally {
    execFileSync('docker', ['rm', id], { stdio: 'ignore' });
  }
  chmodSync(out, 0o755);
  return out;
}

const child = spawn(serverBinary(), ['test-server', port], {
  cwd: ROOT,
  env: { ...process.env, PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'test' },
  stdio: 'inherit',
});
for (const sig of ['SIGTERM', 'SIGINT']) process.on(sig, () => child.kill(sig));
child.on('exit', (code, signal) => process.exit(code ?? (signal ? 0 : 1)));
