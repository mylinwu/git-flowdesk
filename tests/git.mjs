/** 测试只在独立目录内创建 Git 仓库。 */
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { resolve, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

export const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
for (const dir of ['.lab', '.artifacts']) mkdirSync(join(root, dir), { recursive: true })

export function git(cwd, ...args) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')))
  return execFileSync('git', ['-C', cwd, ...args], {
    encoding: 'utf8',
    env: { ...env, GIT_TERMINAL_PROMPT: '0' },
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'pipe'],
  }).trim()
}
