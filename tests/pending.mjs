/** 外部发起合并、本机 Codex 批量建议、一次确认后暂存、完成提交。 */
import { join } from 'node:path'
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { root, git } from './git.mjs'
import { start } from './desktop.mjs'
const base = join(root, '.lab', 'pending-' + Date.now())
const repo = join(base, '无冲突之外的代码')
mkdirSync(repo, { recursive: true })
const g = (...args) => git(repo, ...args)
const put = (n, t) => writeFileSync(join(repo, n), t)
const read = (n) => readFileSync(join(repo, n), 'utf8')
g('init', '-b', 'master')
for (const [k, v] of Object.entries({
  'user.name': 'FlowDesk Lab',
  'user.email': 'test@example.invalid',
  'commit.gpgsign': 'false',
  'core.autocrlf': 'false',
}))
  g('config', k, v)
function c(msg, a, b) {
  put('guard.ts', 'export const config = {\n  timeout: 30,\n' + a + '}\n')
  put('logout.ts', 'export function logout() {\n  clearToken()\n' + b + '}\n')
  g('add', '.')
  g('commit', '-m', msg)
}
c('chore: 初始化', '', '')
g('branch', 'fix/login')
c('fix: 清除过期信息并记录日志', '  logOnce: true,\n', '  clearCache()\n')
g('switch', 'fix/login')
c('fix: 登录过期时仅跳转一次', '  redirectOnce: true,\n', '  redirectToLoginOnce()\n')
const here = g('rev-parse', 'HEAD')
assert.throws(() => g('merge', '--no-edit', 'master'))
assert.equal(g('diff', '--name-only', '--diff-filter=U').split('\n').length, 2)
const original = read('guard.ts')
put('guard.ts', original + '// 保留我的手工修改\n')
const { page: p, dir, close, shot, errors } = await start({ repo, home: join(base, 'app') })
const id = (n) => p.locator('[data-id="' + n + '"]')
const wait = (sel, timeout = 35000) => p.locator(sel).first().waitFor({ timeout })
try {
  console.log('测试目录', base)
  await id('work').click()
  await wait('[data-id=resolve-pending]')
  await id('resolve-pending').click()
  await wait('.merge-pane .notice.error')
  assert.match(await p.locator('.merge-pane').innerText(), /已被编辑|手动修改/)
  assert.ok(read('guard.ts').includes('// 保留我的手工修改'))
  assert.equal(g('rev-parse', 'HEAD'), here)
  put('guard.ts', original)
  console.log('✓ 已拒绝覆盖其他工具修改的冲突文件')
  await id('settings').click()
  await id('agent-settings').click()
  await p.locator('input[type=radio][value=review]').check()
  await p.getByText('保存设置', { exact: true }).click()
  await p.locator('.preferences .action-bar').waitFor({ state: 'hidden' })
  await id('inspect-tab').click()
  await id('refresh').click()
  await p.locator('.statusbar .spin').waitFor({ state: 'hidden' })
  await wait('[data-id=resolve-pending]')
  await shot('pending-initial')
  await id('resolve-pending').click()
  await wait('[data-id=approve-batch],.merge-pane .notice.error', 200000)
  assert.equal(
    await p.locator('.answer').count(),
    2,
    (await p.locator('.merge-pane').innerText()).slice(-800),
  )
  assert.equal(read('guard.ts'), original)
  await shot('pending-review')
  await id('approve-batch').click()
  await wait('.merge-pane .result-card.success, .merge-pane .notice.error', 50000)
  assert.equal(g('ls-files', '-u'), '')
  assert.equal(g('rev-parse', 'HEAD'), here)
  assert.match(read('guard.ts'), /logOnce/)
  assert.match(read('guard.ts'), /redirectOnce/)
  assert.match(read('logout.ts'), /clearCache/)
  assert.match(read('logout.ts'), /redirectToLoginOnce/)
  console.log('✓ 一次确认全部，已暂存，未提前创建提交')
  await p.getByRole('button', { name: '去完成合并提交' }).click()
  await wait('[data-id=message]')
  assert.match(await id('message').inputValue(), /^merge: /)
  await shot('pending-final')
  await id('commit').click()
  await wait('.commit-entry')
  assert.equal(g('rev-list', '--parents', '--max-count=1', 'HEAD').split(' ').length, 3)
  assert.equal(g('status', '--porcelain'), '')
  assert.ok(
    !JSON.parse(readFileSync(join(dir, 'workspace.json'), 'utf8')).repos[0].records.some((x) =>
      x.detail.includes('clearToken'),
    ),
  )
  console.log('✓ 原合并正常完成，双父提交与工作树状态均正确')
  await id('records').click()
  await p.getByText('保留操作前版本', { exact: true }).first().click()
  await id('confirm').click()
  await wait('[data-type=local][data-ref^="refs/heads/rescue/"]')
  assert.equal(g('for-each-ref', '--format=%(objectname)', 'refs/heads/rescue/'), here)
  assert.equal(g('branch', '--show-current'), 'fix/login')
  assert.equal(errors.length, 0)
  console.log('✓ 操作前版本已存入独立分支，当前工作树不变')
} catch (e) {
  await shot('pending-error')
  console.error(e, (await p.locator('body').innerText()).slice(-950))
  process.exitCode = 1
} finally {
  await close()
}
