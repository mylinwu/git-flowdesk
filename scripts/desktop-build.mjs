import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { readFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { paths, checkBinary } from './privacy.mjs'

const require = createRequire(import.meta.url)
const cli = join(dirname(require.resolve('@tauri-apps/cli/package.json')), 'tauri.js')
const extra =
  process.env.CARGO_ENCODED_RUSTFLAGS?.split('\x1f') ??
  (process.env.RUSTFLAGS || '').trim().split(/\s+/).filter(Boolean)
for (const [i, prefix] of paths.entries()) {
  for (const from of new Set([prefix, prefix.replaceAll('\\', '/')])) {
    extra.push('--remap-path-prefix=' + from + '=/build/' + i)
  }
}
const config = {
  bundle: {
    resources: {
      '../.artifacts/distribution/THIRD_PARTY_NOTICES.txt': 'THIRD_PARTY_NOTICES.txt',
      '../.artifacts/distribution/dependencies.json': 'dependencies.json',
    },
  },
}
const args = process.argv.includes('--no-bundle')
  ? ['--no-bundle']
  : ['--bundles', 'nsis', '--config', JSON.stringify(config)]
execFileSync(process.execPath, [cli, 'build', ...args], {
  stdio: 'inherit',
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: extra.join('\x1f') },
})
checkBinary(readFileSync('src-tauri/target/release/flowdesk.exe'))
console.log('✓ Windows 程序未发现当前用户目录和项目绝对路径')
