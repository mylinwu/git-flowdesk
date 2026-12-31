/** 模拟恢复遇到冲突、AI 关闭、退出重启，再把记录取到新开的工作树。 */
import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { join } from 'node:path'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'

const base = join(root, '.lab', 'recovery-' + Date.now())
const repo = join(base, 'order-console')
const target = join(base, 'test')
const safety = join(base, 'recovery')
const home = join(base, 'app')
const remote = join(base, 'origin.git')
const source = 'feature/export'
const other = 'rescue/orders-' + 'local-draft-'.repeat(5) + '中文'
const g = (...args) => git(repo, ...args)
mkdirSync(repo, { recursive: true })
g('init', '-b', 'master')
for (const [k, v] of Object.entries({
  'user.name': '林舟',
  'user.email': 'test@example.invalid',
  'commit.gpgsign': 'false',
  'core.autocrlf': 'false',
}))
  g('config', k, v)
const name = 'columns.ts'
const put = (d, x) => writeFileSync(join(d, name), x + '\n')
const read = (d) => readFileSync(join(d, name), 'utf8').trim()
const initial = "export const columns = ['id']"
const local = "export const columns = ['id', 'status']"
const incoming = "export const columns = ['id', 'amount']"
put(repo, initial)
g('add', '.')
g('commit', '-m', 'feat(order): 初始化导出列')
g('branch', 'test')
const original = g('rev-parse', 'HEAD')
git(base, 'init', '--bare', '-b', 'master', remote)
g('remote', 'add', 'origin', remote)
g('push', '-u', 'origin', 'test')
g('switch', '-c', source)
put(repo, incoming)
g('commit', '-am', 'feat(order): 导出订单金额')
const tip = g('rev-parse', 'HEAD')
g('worktree', 'add', target, 'test')
put(target, local)
git(target, 'add', name)
writeFileSync(join(repo, 'other.ts'), '// 保留在来源工作树中\n')
async function session(cb) {
  const { page: p, errors, shot, close } = await start({ repo, home })
  const id = (k) => p.locator('[data-id="' + k + '"]')
  const tree = (branch) => p.locator('[data-type=local][data-ref="refs/heads/' + branch + '"]')
  const wait = (s) => p.locator(s).first().waitFor({ timeout: 60000, state: 'visible' })
  const ready = () =>
    p.waitForFunction(
      () =>
        !document.querySelector(
          '.statusbar .spin,.activity .spin,dialog[open],.busy-inline,.loading-box,.stash-panel .spin',
        ),
      undefined,
      { timeout: 60000 },
    )
  try {
    await wait('[data-id=history]')
    await ready()
    await cb({ p, id, tree, wait, ready, shot })
    assert.deepEqual(errors, [])
  } catch (error) {
    await shot('recovery-error').catch(() => {})
    console.error((await p.locator('body').innerText()).slice(-1100))
    throw error
  } finally {
    await close()
  }
}
let saved
await session(async ({ p, id, tree, wait, ready, shot }) => {
  await id('settings').click()
  await id('agent-settings').click()
  await id('allow-ai').click()
  await id('save-settings').click()
  await id('save-settings').waitFor({ state: 'hidden' })
  await ready()
  await tree(source).dragTo(tree('test'))
  await wait('[data-id=auto-shelf]')
  await p.locator('[data-mode=push]').click()
  await wait('[data-id=auto-shelf]')
  await id('execute-merge').click()
  await wait('.result-card,.merge-pane .notice.error')
  await ready()
  const summary = await p.locator('.merge-pane').innerText()
  assert.match(summary, /本地合并已完成/)
  assert.match(summary, /未推送/)
  assert.doesNotMatch(summary, /重试推送/)
  assert.equal(g('rev-parse', 'test'), tip)
  assert.equal(g('rev-parse', 'origin/test'), original)
  assert.equal(read(target), incoming)
  assert.equal(g('status', '--porcelain'), '?? other.ts')
  saved = g('rev-parse', 'refs/stash')
  assert.equal(g('show', saved + '^2:' + name), local)
  assert.equal(g('stash', 'list', '--format=%H'), saved)
  await id('review-stashes').click()
  await wait('[data-id=stash-diff] .d2h-diff-table')
  await ready()
  assert.equal(
    await id('stash-target')
      .inputValue()
      .then((path) => path.replaceAll('\\', '/')),
    target.replaceAll('\\', '/'),
  )
  await shot('retained')
})
g('worktree', 'add', '-b', other, safety, original)
await session(async ({ p, id, wait, ready, shot }) => {
  await wait('[data-id=stashes-tab] .retained')
  await id('settings').click()
  await id('theme').selectOption('dark')
  await id('inspect-tab').click()
  await id('stashes-tab').click()
  await wait('[data-id=stash-diff] .d2h-diff-table')
  await id('stash-target').selectOption({ label: other })
  await wait('[data-id=stash-apply]')
  await ready()
  await p.setViewportSize({ width: 1010, height: 640 })
  await p.waitForTimeout(160)
  const hidden = await p.evaluate(() =>
    Array.from(
      document.querySelectorAll(
        '.stash-panel button,.stash-panel .row,.panel-nav,.stash-panel .record',
      ),
    )
      .filter((e) => e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 3 && !e.matches('.truncate'))
      .map((e) => [e.className, e.scrollWidth - e.clientWidth]),
  )
  await shot('retained-narrow')
  assert.deepEqual(hidden, [])
  assert.match(await p.locator('.record-controls').innerText(), /来自 test/)
  await id('stash-remove').check()
  await id('stash-apply').click()
  await wait('.result-card,.merge-pane .notice.error')
  await ready()
  assert.equal(
    await p.locator('.result-card.success').count(),
    1,
    await p.locator('.merge-pane').innerText(),
  )
  await id('show-restored').click()
  await ready()
  assert.equal(g('stash', 'list'), '')
  assert.equal(read(safety), local)
  assert.equal(git(safety, 'show', ':' + name), local)
  assert.equal(git(safety, 'rev-parse', 'HEAD'), original)
  assert.equal(g('rev-parse', 'test'), tip)
  assert.equal(read(target), incoming)
  assert.equal(g('rev-parse', 'origin/test'), original)
  assert.equal(g('status', '--porcelain'), '?? other.ts')
})
console.log(
  '✓ 关闭 AI 后恢复冲突保留备份并停止推送。重启后取到另一工作树，原分支与暂存内容正确。窄屏深色布局通过。',
)
