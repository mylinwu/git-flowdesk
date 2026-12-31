/** 较多引用、翻页与长文本。使用 fast-import 写入测试数据，不产生网络访问。 */
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
import { start } from './desktop.mjs'
import { root, git } from './git.mjs'

const base = join(root, '.lab', 'scale-' + Date.now())
const repo = join(base, 'storefront-review')
mkdirSync(repo, { recursive: true })
const g = (...args) => git(repo, ...args)
function input(command, args, data) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('GIT_')))
  execFileSync('git', ['-C', repo, command, ...args], { env, windowsHide: true, input: data })
}
g('init', '-b', 'initial')
g('remote', 'add', 'origin', join(base, 'synthetic.git'))
const task = 'feature/order-' + 'checkout-and-export-selected-'.repeat(3) + 'columns'
const fmt = (s) => 'data ' + Buffer.byteLength(s) + '\n' + s + '\n'
let history = ''
for (let n = 1; n <= 85; n++) {
  const title =
    n === 85
      ? 'feat(order): 在编号、客户名称和时间范围筛选条件下保留自定义订单字段的显示顺序，支持多语言导出以及用户自定义导出模板的字段排列顺序'
      : 'feat: 保存第 ' + n + ' 次视图设置'
  history +=
    'commit refs/heads/' +
    task +
    '\ncommitter 开发者 ' +
    n +
    ' <test@example.invalid> ' +
    (1700000000 + n) +
    ' +0800\n' +
    fmt(title)
  history +=
    'M 100644 inline src/orders/columns.ts\n' + fmt('export const version = ' + n + '\n') + '\n'
}
input('fast-import', ['--quiet'], history + 'done\n')
g('switch', task)
const startOid = g('rev-parse', 'HEAD~84')
const head = g('rev-parse', 'HEAD')
const refs = ['create refs/heads/master ' + startOid, 'create refs/heads/test ' + startOid]
for (let n = 0; n < 1500; n++) {
  const name = 'feature/issue-' + String(n).padStart(4, '0')
  refs.push('create refs/remotes/origin/' + name + ' ' + head)
  if (n < 180) refs.push('create refs/heads/' + name + ' ' + startOid)
}
input('update-ref', ['--stdin'], refs.join('\n') + '\n')
const begin = Date.now()
const { page: p, shot, close, errors } = await start({ repo, home: join(base, 'state') })
const id = (k) => p.locator('[data-id="' + k + '"]')
const wait = (s) => p.locator(s).first().waitFor({ timeout: 45000 })
const fits = async () =>
  assert.deepEqual(
    await p.evaluate(() =>
      [
        ...document.querySelectorAll(
          '.app-shell,.pane,.row,button,.merge-options,.panel-nav,.ref-main,.summary,.preflight,.task-entry',
        ),
      ]
        .filter(
          (e) =>
            e.clientWidth &&
            e.scrollWidth - e.clientWidth > 4 &&
            !e.matches('.truncate,.ref-link') &&
            !e.closest('.truncate'),
        )
        .map((e) => [e.className, e.scrollWidth - e.clientWidth, e.innerText.slice(0, 60)])
        .slice(0, 8),
    ),
    [],
  )
try {
  await wait('.d2h-diff-table')
  console.log('✓ 183 条本地分支、1500 条远程分支，启动至首次显示差异', Date.now() - begin, 'ms')
  assert.equal(await p.locator('.commit-entry').count(), 40)
  assert.equal(await p.locator('[data-type=remote]').count(), 0)
  await p.setViewportSize({ width: 1010, height: 640 })
  await shot('scale-history')
  await fits()
  for (const n of [80, 85]) {
    await p.locator('.commit-list .more').click()
    await p.waitForFunction((n) => document.querySelectorAll('.commit-entry').length === n, n)
  }
  assert.equal(await p.locator('.commit-list .more').count(), 0)
  await p.locator('button[title="筛选提交"]').click()
  await p.locator('.compact-input').fill('开发者 53')
  assert.equal(await p.locator('.commit-entry').count(), 1)
  await p.locator('.commit-entry').click()
  await p.locator('.summary').getByText('feat: 保存第 53 次视图设置').waitFor()
  await p.keyboard.press('Control+k')
  const query = Date.now()
  await id('search').fill('1499')
  await wait('[data-type=remote]')
  console.log('✓ 85 条历史翻页与作者查找，搜索远端引用', Date.now() - query, 'ms')
  assert.equal(await p.locator('.ref-row').count(), 1)
  await id('search').press('Enter')
  assert.match(
    await p.locator('.ref-row.selected').getAttribute('data-ref'),
    /origin\/feature\/issue-1499/,
  )
  await p.keyboard.press('Escape')
  await p.locator('.ref-row.tree').click()
  await wait('.commit-entry')
  await id('merge').click()
  await wait('.preflight')
  await shot('scale-preflight')
  await fits()
  await id('source').click()
  const open = Date.now()
  await wait('.merge-options input')
  const shown = await p.locator('.merge-options button').count()
  await p.locator('.merge-options input').fill('1499')
  await p.locator('[data-option="refs/remotes/origin/feature/issue-1499"]').waitFor()
  console.log('✓ 打开并筛选来源', shown, '项', Date.now() - open, 'ms')
  assert.equal(await p.locator('.merge-options button').count(), 1)
  await fits()
  assert.equal(g('rev-parse', 'HEAD'), head)
  assert.equal(g('rev-parse', 'test'), startOid)
  assert.deepEqual(errors, [])
} catch (e) {
  console.error(e, (await p.locator('body').innerText()).slice(-720))
  await shot('scale-failed')
  process.exitCode = 1
} finally {
  await close()
}
