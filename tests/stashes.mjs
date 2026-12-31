/** 所有改动与远程都在独立练习仓库。仅 --live-ai 可调用本机模型，内容为合成样例。 */
import { start } from './desktop.mjs'
import { root, git } from './git.mjs'
import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs'
import { join, dirname } from 'node:path'
import assert from 'node:assert/strict'
const live = process.argv.includes('--live-ai')
const review = live && process.argv.includes('--review')
const lab = join(root, '.lab', 'stashes-' + Date.now())
const repo = join(lab, 'order-console')
const remote = join(lab, 'team.git')
const branch = 'feature/order-export'
const path = 'src/order/columns.ts'
const draft = 'tests/导出 [列].spec.ts'
const base = "export const fields = ['id', 'amount']\n"
const staged = "export const fields = ['id', 'amount', 'status']\n"
const working = staged + "export const fileName = '我的订单'\n"
const untracked = "expect(fields).toContain('status')\n"
const g = (...args) => git(repo, ...args)
function put(name, text) {
  const file = join(repo, name)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, text)
}
const read = (name) => readFileSync(join(repo, name), 'utf8')
mkdirSync(repo, { recursive: true })
g('init', '-b', 'master')
for (const [key, value] of Object.entries({
  'user.name': '林舟',
  'user.email': 'test@example.invalid',
  'commit.gpgsign': 'false',
  'core.autocrlf': 'false',
  'core.quotePath': 'false',
}))
  g('config', key, value)
put('.gitignore', '.env\nnode_modules/\n')
put('.env', 'DEMO=1\n')
put(path, base)
const filter = (add = '') => 'export const filter = {\n  enabled: true,\n' + add + '}\n'
const prepare = (add = '') => 'export function prepareExport() {\n  checkAccess()\n' + add + '}\n'
put('src/order/filter.ts', filter())
put('src/order/prepare.ts', prepare())
g('add', '.')
g('commit', '-m', 'feat(order): 按订单列表导出')
g('branch', 'test')
g('switch', '-c', 'fix/price-format')
put('src/order/amount.ts', 'export const digits = 2\n')
g('add', '.')
g('commit', '-m', 'fix(order): 保留两位小数')
const fix = g('rev-parse', 'HEAD')
g('switch', '-c', branch, 'master')
git(lab, 'init', '--bare', '-b', 'master', remote)
g('remote', 'add', 'origin', remote)
g('push', '--set-upstream', 'origin', branch)
const old = g('rev-parse', 'HEAD')
g('switch', '-c', 'preview')
if (live) {
  put('src/order/filter.ts', filter('  skipHidden: true,\n'))
  put('src/order/prepare.ts', prepare('  removeHiddenColumns()\n'))
} else put('README.md', '# 订单中心\n')
g('add', '.')
g('commit', '-m', 'fix(order): 避免导出隐藏列')
const tip = g('rev-parse', 'HEAD')
g('push', 'origin', 'HEAD:refs/heads/' + branch)
g('switch', branch)
if (live) {
  put('src/order/filter.ts', filter('  keepOrder: true,\n'))
  put('src/order/prepare.ts', prepare('  applyColumnOrder()\n'))
  if (review) g('add', 'src/order/filter.ts')
} else {
  put(path, staged)
  put(draft, untracked)
}
function intact() {
  assert.equal(g('show', ':' + path), staged.trim())
  assert.equal(read(path), working)
  assert.equal(read(draft), untracked)
  assert.equal(read('.env'), 'DEMO=1\n')
  assert.equal(
    g('status', '-z', '--porcelain', '--untracked-files=all'),
    'MM ' + path + '\0?? ' + draft + '\0',
  )
}
const { page: p, shot, close, errors } = await start({ repo, home: join(lab, 'app') })
const id = (key) => p.locator('[data-id="' + key + '"]')
const wait = (sel, timeout = 50000) => p.locator(sel).first().waitFor({ state: 'visible', timeout })
const row = (name, type = 'local') =>
  p.locator('[data-type="' + type + '"][data-ref="refs/heads/' + name + '"]')
const ready = () =>
  p.waitForFunction(
    () =>
      !document.querySelector(
        '.busy-inline,dialog[open],.statusbar .spin,.activity .spin,.loading-box,.diff-loader .spin,.stash-panel .spin',
      ),
    undefined,
    { timeout: 50000 },
  )
const clear = async () => {
  const b = p.locator('.toast button[title="关闭通知"]')
  for (let i = 0; i < 4 && (await b.count()); i++)
    await b
      .first()
      .click({ timeout: 900 })
      .catch(() => {})
}
async function restored() {
  await wait('.result-card, .merge-pane .notice.error', live ? 225000 : 60000)
  await ready()
  assert.equal(
    await p.locator('.result-card.success').count(),
    1,
    (await p.locator('.merge-pane').innerText()).slice(-1200),
  )
}
const shotFull = async (name) => {
  await clear()
  await p.waitForTimeout(210)
  await shot(name)
}
try {
  await wait('.commit-entry')
  if (review) {
    await id('settings').click()
    await id('agent-settings').click()
    await p.locator('input[type=radio][value=review]').check()
    await id('save-settings').click()
    await id('save-settings').waitFor({ state: 'hidden' })
    await ready()
  }
  await id('inspect-tab').click()
  await id('work').click()
  await wait('[data-id=stage-file]')
  await ready()
  if (!live) {
    await p.locator('.file-row[data-file="' + path + '"] .node').click()
    await id('stage-file').click()
    await p.locator('[data-id=stage-file]').filter({ hasText: '取消暂存' }).waitFor()
    assert.equal(g('diff', '--cached', '--name-only'), path)
    await ready()
    const other = p.locator('.file-row[data-file="' + draft + '"]')
    await other.hover()
    await other.locator('[data-id=quick-stage]').click()
    await other.locator('[title^="取消暂存"]').waitFor()
    await ready()
    assert.equal(g('diff', '--cached', '--name-only'), path + '\n' + draft)
    await other.hover()
    await other.locator('[data-id=quick-stage]').click()
    await other.locator('[title="暂存此文件"]').waitFor()
    await ready()
    assert.equal(g('diff', '--cached', '--name-only'), path)
    await id('stage-file').click()
    await p.locator('.picker-line select').waitFor({ state: 'hidden' })
    assert.equal(g('diff', '--cached', '--name-only'), '')
    assert.equal(read(path), staged)
    assert.equal(await p.locator('.file-row input:checked').count(), 0)
    await id('stage-file').click()
    await p.locator('.picker-line select').waitFor()
    await ready()
    put(path, working)
    await id('refresh').click()
    await ready()
    await id('stage-file').click()
    await wait('[data-id=confirm-unstage]')
    assert.equal(g('show', ':' + path), staged.trim())
    await p.locator('.stage-alert button').first().click()
    intact()
    const message = 'feat(order): 在导出列中显示订单状态'
    await id('message').fill(message)
    await p.keyboard.press('Control+Shift+s')
    await wait('[data-id=stash-note]')
    await ready()
    await id('stash-include').uncheck()
    assert.match(await id('stash-save').innerText(), /1 个文件/)
    await id('stash-include').check()
    assert.match(await id('stash-save').innerText(), /2 个文件/)
    await id('stash-note').fill('订单导出 · 列顺序与状态字段')
    await id('stash-save').click()
    await wait('[data-id=stash-diff] .d2h-diff-table')
    await wait('[data-id=stash-clean]')
    await ready()
    assert.equal(g('status', '--porcelain'), '')
    assert.equal(g('rev-parse', 'HEAD'), old)
    assert.equal(existsSync(join(repo, draft)), false)
    assert.equal(read('.env'), 'DEMO=1\n')
    assert.equal(await id('stash-part').count(), 3)
    assert.equal(await id('stash-remove').isChecked(), false)
    await shotFull('stash-saved')
    for (const [i, text] of ['status', '我的订单', 'expect'].entries()) {
      await id('stash-part').nth(i).click()
      await p.locator('.stash-panel .d2h-diff-table').filter({ hasText: text }).first().waitFor()
    }
    await id('stash-apply').click()
    await restored()
    intact()
    assert.equal(g('stash', 'list', '--format=%H').length, 40)
    await id('show-restored').click()
    await ready()
    assert.equal(await id('message').inputValue(), message)
    assert.equal(await p.locator('.picker-line select').inputValue(), 'stage')
    await row(branch, 'tree').click({ button: 'right' })
    await id('open-stashes').click()
    if ((await id('stash-entry').first().getAttribute('aria-expanded')) !== 'true')
      await id('stash-entry').first().click()
    await id('stash-drop').click()
    await wait('[data-id=stash-confirm-drop]')
    assert.ok(g('stash', 'list').includes('订单导出'))
    await id('stash-confirm-drop').click()
    await wait('.empty-list')
    await ready()
    assert.equal(g('stash', 'list'), '')
    intact()
    console.log(
      '✓ 单文件暂存、取消、部分暂存提醒，快捷键、本地搁置、三组差异、保留记录恢复、二次确认删除',
    )
    await id('inspect-tab').click()
  }
  await ready()
  await id('pull').click()
  await wait('dialog [data-id=auto-shelf]')
  assert.match(await id('confirm').innerText(), /搁置并拉取/)
  assert.equal(g('stash', 'list'), '')
  assert.equal(g('rev-parse', 'HEAD'), old)
  if (!live) intact()
  await id('confirm').click()
  let history
  if (review) {
    await wait('[data-id=approve-batch],.merge-pane .notice.error,.result-card.success', 260000)
    await ready()
    assert.equal(
      await id('approve-batch').count(),
      1,
      (await p.locator('.merge-pane').innerText()).slice(-700),
    )
    assert.equal(await p.locator('.answer').count(), 2)
    const answers = await p.locator('.answer summary.row').allInnerTexts()
    assert.match(answers.join(' '), /暂存区/)
    assert.match(answers.join(' '), /工作区/)
    assert.equal(g('rev-parse', 'HEAD'), tip)
    assert.equal(g('status', '--porcelain'), '')
    assert.ok(g('stash', 'list').includes('FlowDesk:auto:'))
    history = g('reflog', 'show', '--format=%H', branch)
    await shotFull('stash-review')
    await id('approve-batch').click()
    await wait('.result-card.success,.merge-pane .notice.error')
  }
  await restored()
  if (review) {
    assert.equal(g('reflog', 'show', '--format=%H', branch), history)
    assert.match(g('show', ':src/order/filter.ts'), /keepOrder/)
  }
  assert.equal(g('rev-parse', 'HEAD'), tip)
  assert.equal(g('stash', 'list'), '')
  if (live) {
    const f = read('src/order/filter.ts'),
      t = read('src/order/prepare.ts')
    assert.ok(f.includes('skipHidden') && f.includes('keepOrder'), f)
    assert.ok(t.includes('applyColumnOrder') && t.includes('removeHiddenColumns'), t)
    assert.equal(await p.locator('.answer').count(), 2)
    assert.equal(g('diff', '--cached', '--name-only'), review ? 'src/order/filter.ts' : '')
    assert.equal(g('diff', '--name-only', '--diff-filter=U'), '')
    assert.equal(await id('approve-batch').count(), 0)
    await shotFull(review ? 'stash-reviewed' : 'stash-ai')
    console.log(
      review
        ? '✓ 两层冲突集中确认一次，确认前无写入，恢复后暂存范围准确且未重复拉取'
        : '✓ 本机 AI 批量解决两个恢复冲突，保留本地和远端意图，无二次确认、无误暂存',
    )
  } else {
    intact()
    assert.equal(read('README.md'), '# 订单中心\n')
    await shotFull('stash-pulled')
    await id('show-restored').click()
    await ready()
    await row('fix/price-format').dragTo(row(branch))
    await wait('.preflight')
    await wait('.merge-pane [data-id=auto-shelf]')
    assert.equal(g('stash', 'list'), '')
    intact()
    await shotFull('stash-preflight')
    await id('execute-merge').click()
    await restored()
    intact()
    assert.equal(g('branch', '--show-current'), branch)
    assert.equal(g('stash', 'list'), '')
    g('merge-base', '--is-ancestor', fix, 'HEAD')
    assert.equal(g('rev-parse', 'origin/' + branch), tip)
    assert.equal(g('show', 'HEAD:' + path), base.trim())
    assert.equal(read('src/order/amount.ts'), 'export const digits = 2\n')
    console.log('✓ 拉取与拖放合并自动搁置，保护同文件部分暂存、未跟踪及忽略文件，合并提交未混入草稿')
  }
  assert.deepEqual(errors, [])
} catch (e) {
  await shot(live ? 'stash-ai-failed' : 'stash-failed').catch(() => {})
  console.error(e, (await p.locator('body').innerText()).slice(-1120))
  throw e
} finally {
  await close()
}
