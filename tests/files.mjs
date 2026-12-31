/** 只在独立的本机仓库里核查树形选择、选区和暂存区。 */
import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { join, dirname } from 'node:path'
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
const lab = join(root, '.lab', 'files-' + Date.now())
const repo = join(lab, 'order-console')
const home = join(lab, 'state')
const g = (...args) => git(repo, ...args)
mkdirSync(repo, { recursive: true })
g('init', '-b', 'master')
g('config', 'user.name', '林舟')
g('config', 'user.email', 'test@example.invalid')
g('config', 'commit.gpgsign', 'false')
g('config', 'core.quotePath', 'false')
const data = {
  'src/order/columns.ts': "export const columns = ['id', 'customer']\n",
  'src/order/export.ts': 'export function exportOrder(order: Order) {\n  return serialize(order)\n}\n',
  'src/order/ui/ColumnPicker.vue': '<template>选择列</template>\n',
  'src/shared/columns.ts': "export const defaultFields = ['id']\n",
  'src/main.ts': "export const title = '订单'\n",
  'tests/unit/导出 [列].spec.ts': 'expect(exportOrder(row)).toBeDefined()\n',
  'README.md': '# 订单中心\n',
}
function write(path, content) {
  const file = join(repo, path)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, content)
}
for (const [path, content] of Object.entries(data)) write(path, content)
g('add', '.')
g('commit', '-m', 'feat(order): 初始化订单列表')
g('branch', 'test')
g('switch', '-c', 'feature/order-export')
for (const [path, content] of Object.entries(data)) write(path, content + '\n')
write('src/order/columns.ts', "export const columns = ['id', 'customer', 'status']\n")
write(
  'src/order/export.ts',
  [
    'export function exportOrder(',
    '  order: Order,',
    '  visibleColumns: Column[],',
    ') {',
    '  const fields = visibleColumns.map(column => column.key)',
    '  return serialize(order, fields)',
    '}',
    '',
  ].join('\n'),
)
write('src/shared/.env.local', 'DEMO=1\n')
const changed = Object.keys(data).length
const order = 'src/order'
const filename = 'src/order/export.ts'
const draft = 'feat(order): 按当前视图导出订单列'
const checked = '.file-row input:checked'
async function session(verify) {
  const { page: p, shot, errors, close } = await start({ repo, home })
  const id = (key) => p.locator('[data-id="' + key + '"]')
  const dir = (path) => p.locator('[data-folder="' + path + '"]')
  const file = (path) => p.locator('.file-row[data-file="' + path + '"]')
  const wait = (selector) => p.locator(selector).first().waitFor({ state: 'visible', timeout: 50000 })
  const ready = () =>
    p.waitForFunction(
      () =>
        !document.querySelector(
          '.busy-inline, .loading-box, dialog[open], .activity .spin, .statusbar .spin, .diff-loader .spin',
        ),
      undefined,
      { timeout: 45000 },
    )
  try {
    await wait('.commit-entry')
    await id('inspect-tab').click()
    await id('work').click()
    await wait('.file-row')
    await ready()
    await verify({ p, shot, id, dir, file, ready, wait })
    assert.deepEqual(errors, [])
  } catch (e) {
    console.log((await p.locator('body').innerText()).slice(0, 1100))
    await shot('files-failure').catch(() => {})
    throw e
  } finally {
    await close()
  }
}
await session(async ({ p, shot, id, dir, file, ready, wait }) => {
  assert.equal(await id('tree-view').getAttribute('aria-pressed'), 'true')
  assert.equal(await p.locator(checked).count(), changed)
  assert.equal(await dir('tests/unit').locator('b').innerText(), 'tests/unit')
  assert.equal(
    await dir('src/shared')
      .locator('input')
      .evaluate((el) => el.indeterminate),
    true,
  )
  assert.equal(await file('src/shared/.env.local').locator('input').isChecked(), false)
  await id('all-files').click()
  assert.equal(await p.locator(checked).count(), 0)
  await dir(order).locator('input').click()
  assert.equal(await p.locator(checked).count(), 3)
  assert.equal(await file('src/shared/columns.ts').locator('input').isChecked(), false)
  assert.equal(await file('src/order/columns.ts').locator('input').isChecked(), true)
  assert.ok(
    await dir('src')
      .locator('input')
      .evaluate((el) => el.indeterminate),
  )
  await id('message').fill(draft)
  await file(filename).locator('button.node').click()
  await wait('.patch-view .d2h-diff-table')
  await ready()
  await p.waitForFunction(() => document.body.innerText.includes('visibleColumns'))
  await shot('files-tree')
  await dir(order).locator('button').click()
  assert.equal(await file(filename).count(), 0)
  assert.equal(await dir(order).locator('input').isChecked(), true)
  await id('list-view').click()
  assert.equal(await p.locator('.dir-row').count(), 0)
  assert.equal(await p.locator(checked).count(), 3)
  assert.equal(await p.locator('.file-row.selected').getAttribute('data-file'), filename)
  assert.equal(await id('message').inputValue(), draft)
  await shot('files-flat')
  await id('tree-view').click()
  await file(filename).waitFor({ state: 'visible' })
  await id('fold-files').click()
  assert.equal(await p.locator('.file-row').count(), 1)
  await id('fold-files').click()
  assert.equal(await p.locator(checked).count(), 3)
  await dir(order).locator('button').focus()
  await p.keyboard.press('ArrowLeft')
  assert.equal(await dir(order).getAttribute('aria-expanded'), 'false')
  await p.keyboard.press('ArrowRight')
  assert.equal(await dir(order).getAttribute('aria-expanded'), 'true')
  await p.keyboard.press('Space')
  assert.equal(await p.locator(checked).count(), 0)
  await p.keyboard.press('Space')
  await p.keyboard.press('Alt+ArrowDown')
  await file('src/shared/.env.local').locator('button.node').waitFor()
  assert.equal(await p.locator('.file-row.selected').getAttribute('data-file'), 'src/shared/.env.local')
  await file('tests/unit/导出 [列].spec.ts').locator('button.node').click()
  await ready()
  assert.equal(await id('message').inputValue(), draft)
  await id('fold-files').click()
  await p.keyboard.press('Control+p')
  await p.locator('.quick-input input').fill('/tests 导出')
  await p.keyboard.press('Enter')
  await file('tests/unit/导出 [列].spec.ts').waitFor()
  assert.equal(await dir('src').getAttribute('aria-expanded'), 'false')
  await p.keyboard.press('Control+p')
  await p.locator('.quick-input input').fill('/columns.ts')
  assert.equal(await p.locator('.quick-results [data-command^="file:"]').count(), 2)
  await shot('files-find')
  await p.locator('.quick-input input').fill('shared\\columns.ts')
  await p.locator('[data-command="file:src/shared/columns.ts"]').click()
  await file('src/shared/columns.ts').waitFor()
  assert.equal(await p.locator('.file-row.selected').getAttribute('data-file'), 'src/shared/columns.ts')
  assert.equal(await dir(order).locator('input').isChecked(), true)
  assert.equal(await id('message').inputValue(), draft)
  await dir('src').locator('button').click()
  await id('commit').click()
  await p.waitForFunction(
    () => document.body.innerText.includes('已提交至') || document.querySelector('.toast.error'),
  )
  await ready()
  assert.equal(g('log', '-1', '--format=%s'), draft)
  assert.deepEqual(
    g('diff', '--name-only', 'HEAD^', 'HEAD').split('\n'),
    Object.keys(data)
      .filter((f) => f.startsWith(order + '/'))
      .sort(),
  )
  assert.equal(g('diff', '--cached', '--name-only'), '')
  await id('history').click()
  await wait('.dir-row')
  assert.equal(await p.locator('.dir-row input').count(), 0)
  await id('list-view').click()
  assert.equal(await p.locator('.file-row').count(), 3)
  console.log(
    '✓ 新用户默认树形，三级目录选择、折叠、键盘、中文路径、切换视图和历史。真实提交只含选中目录的三个文件。',
  )
})
g('add', 'src/main.ts')
write('src/main.ts', "export const title = '订单中心'\n")
const staged = g('show', ':src/main.ts')
await session(async ({ p, id, file, dir }) => {
  assert.equal(await id('list-view').getAttribute('aria-pressed'), 'true')
  assert.equal(await p.locator('.picker-line select').inputValue(), 'stage')
  await id('tree-view').click()
  assert.equal(await dir('src').locator('input').isDisabled(), true)
  assert.equal(await file('src/main.ts').locator('input').isDisabled(), true)
  await p.locator('.picker-line select').selectOption('all')
  assert.equal(await file('src/main.ts').locator('input').isChecked(), false)
  await id('all-files').click()
  await dir('src').locator('input').click()
  assert.equal(await file('src/main.ts').locator('input').isChecked(), false)
  assert.equal(await file('src/shared/.env.local').locator('input').isChecked(), false)
  assert.equal(await file('src/shared/columns.ts').locator('input').isChecked(), true)
  assert.equal(g('show', ':src/main.ts'), staged)
  console.log('✓ 重启记住偏好，部分暂存与敏感路径不会被整组选中，Git 暂存内容未变。')
})
