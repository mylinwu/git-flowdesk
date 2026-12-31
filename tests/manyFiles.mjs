/** 在真实桌面运行超过 Windows 单行长度的目录提交。 */
import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const lab = join(root, '.lab', 'many-files-' + Date.now())
const dir = join(lab, 'report-center')
const g = (...args) => git(dir, ...args)
const base = 'src/reports/订单导出/views/columns'
const count = 720
const filename = (i) => base + '/display-field-configuration-for-column-[' + i + '].ts'
const names = Array.from({ length: count }, (_, i) => filename(i))
mkdirSync(join(dir, base), { recursive: true })
g('init', '-b', 'feature/large-directory')
g('config', 'user.name', 'FlowDesk')
g('config', 'user.email', 'test@example.invalid')
g('config', 'commit.gpgsign', 'false')
g('config', 'core.quotepath', 'false')
writeFileSync(join(dir, 'README.md'), '# report\n')
g('add', '.')
g('commit', '-m', 'chore: 初始化')
const old = g('rev-parse', 'HEAD')
writeFileSync(join(dir, 'README.md'), '# keep\n')
for (const name of names) writeFileSync(join(dir, name), 'export const label = "订单列"\n')
assert.ok(names.join(' ').length > 32768)
const { page, shot, close, errors } = await start({ repo: dir, home: join(lab, 'state') })
const id = (key) => page.locator('[data-id="' + key + '"]')
const ready = () =>
  page.waitForFunction(
    () => !document.querySelector('.activity .spin,.statusbar .spin,.busy-inline,.diff-loader .spin'),
    undefined,
    { timeout: 80000 },
  )
const dirRow = page.locator('[data-folder="' + base + '"]')
const row = (name) => page.locator('.file-row[data-file="' + name + '"]')
try {
  await page.locator('.commit-entry').first().waitFor({ timeout: 60000 })
  await id('inspect-tab').click()
  const t = Date.now()
  await id('work').click()
  await dirRow.waitFor({ timeout: 60000 })
  await ready()
  console.log(
    '✓ 展示 721 个改动用时',
    Date.now() - t,
    'ms，首屏实际挂载',
    await page.locator('.file-row').count(),
    '个文件',
  )
  await id('all-files').click()
  await dirRow.locator('input').check()
  assert.match(await page.locator('.editor-actions').innerText(), /720/)
  await dirRow.locator('button').focus()
  await page.keyboard.press('End')
  await page.waitForFunction(() => document.activeElement?.getAttribute('aria-label') === 'README.md')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Enter')
  await page.waitForFunction(
    (path) => document.querySelector('.file-row.selected')?.dataset.file === path,
    filename(count - 1),
  )
  await page.keyboard.press('Control+p')
  await page.locator('.quick-input input').fill('/配置不存在')
  assert.equal(await page.locator('.quick-results .result').count(), 0)
  await page.locator('.quick-input input').fill('/columns [350].ts')
  await page.keyboard.press('Enter')
  await row(filename(350)).waitFor()
  await ready()
  const visible = await row(filename(350)).evaluate((el) => {
    const a = el.getBoundingClientRect(),
      b = el.closest('.file-list').getBoundingClientRect()
    return a.top >= b.top - 1 && a.bottom <= b.bottom + 1
  })
  assert.ok(visible, '定位后的文件在可见区')
  await id('list-view').click()
  await row(filename(350)).waitFor()
  await id('tree-view').click()
  await row(filename(350)).waitFor()
  await id('message').fill('feat(report): 增加整组导出列')
  await shot('many-files')
  if (!process.argv.includes('--read-only')) {
    assert.ok((await page.locator('.file-row').count()) < 130)
    await id('fold-files').click()
    assert.equal(await page.locator('.file-row').count(), 1)
    await id('commit').click()
    await page.waitForFunction(
      () => document.body.innerText.includes('已提交至') || document.querySelector('.toast.error'),
      undefined,
      { timeout: 100000 },
    )
    await ready()
    assert.equal(g('rev-parse', 'HEAD^'), old)
    assert.deepEqual(g('diff', '--name-only', 'HEAD^', 'HEAD').split('\n'), names.sort())
    assert.equal(g('status', '--porcelain'), 'M README.md')
    console.log('✓ 按键跳到末尾，回到第 351 个文件，折叠后一次真实提交 720 条长路径，README 改动保留')
  }
  assert.deepEqual(errors, [])
} catch (e) {
  await shot('many-failed').catch(() => {})
  console.error((await page.locator('body').innerText()).slice(-500))
  throw e
} finally {
  await close()
}
