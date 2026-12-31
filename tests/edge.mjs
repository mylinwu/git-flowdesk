import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const dir = join(root, '.lab', 'edge-' + Date.now())
const repo = join(dir, '结账 项目')
const server = join(dir, '实验远程.git')
mkdirSync(repo, { recursive: true })
const g = (...args) => git(repo, ...args)
const put = (file, text) => writeFileSync(join(repo, file), text)
g('init', '-b', 'master')
for (const [k, v] of [
  ['user.name', 'FlowDesk Tests'],
  ['user.email', 'test@example.invalid'],
  ['core.autocrlf', 'false'],
  ['commit.gpgSign', 'false'],
])
  g('config', k, v)
const file = '金额 & 合计[订单].ts'
put(file, 'export const value = 1\n')
g('add', '--', file)
g('commit', '-m', 'chore: 增加订单测试数据')
g('branch', 'dev')
g('branch', 'test')
git(dir, 'init', '--bare', '-b', 'master', server)
g('remote', 'add', 'origin', server)
g('push', '-u', 'origin', '--all')
g('push', 'origin', 'master:refs/heads/feature/remote-only')
const original = g('rev-parse', 'HEAD')
const safe = 'export const value = 2\n// <img src="x" onerror="window.tainted=true">\n'
put(file, safe)
g('add', '--', file)
put(file, 'export const value = 3\n')
put('invoice.ts', 'export const invoice=true\n')
put('.env.local', 'DEMO_ONLY=synthetic\n')
const { page: p, shot, errors, close } = await start({ repo, home: join(dir, 'settings') })
const id = (k) => p.locator('[data-id="' + k + '"]')
const doc = () => JSON.parse(readFileSync(join(dir, 'settings', 'workspace.json'), 'utf8')).repos[0]
const ready = () =>
  p.waitForFunction(
    () => !document.querySelector('.busy-inline,.statusbar .spin,.activity .spin,dialog,.loading-box'),
    undefined,
    { timeout: 60000 },
  )
const wait = (sel) => p.locator(sel).first().waitFor({ state: 'visible', timeout: 45000 })
const row = (type, ref) =>
  p.locator(
    '[data-type="' +
      type +
      '"][data-ref="refs/' +
      (type === 'remote' ? 'remotes/' : 'heads/') +
      ref +
      '"]',
  )
try {
  await wait('.commit-entry')
  await id('next').click()
  await wait('[data-id=carry]')
  await wait('.d2h-wrapper')
  assert.equal(await p.locator('.d2h-wrapper img').count(), 0)
  assert.equal(await p.evaluate(() => window.tainted), undefined)
  await id('message').fill('fix(invoice): 核对订单金额')
  await id('carry').click()
  await id('branch').fill('fix/check-invoice')
  await shot('edge-carry')
  await id('confirm').click()
  await wait('[data-id=commit]')
  await ready()
  assert.equal(g('branch', '--show-current'), 'fix/check-invoice')
  assert.equal(g('rev-parse', 'master'), original)
  assert.equal(g('show', ':' + file), safe.trim())
  assert.equal(await id('message').inputValue(), 'fix(invoice): 核对订单金额')
  await shot('edge-staged')
  await id('message').focus()
  await p.keyboard.press('Control+Enter')
  await p.waitForFunction(
    () =>
      document.querySelector('[data-id="message"]')?.value === '' &&
      !document.querySelector('.busy-inline'),
  )
  await ready()
  assert.equal(g('show', 'HEAD:' + file), safe.trim())
  assert.equal(readFileSync(join(repo, file), 'utf8'), 'export const value = 3\n')
  assert.equal(g('diff', '--cached', '--name-only'), '')
  assert.ok(g('status', '--porcelain').includes('?? invoice.ts'))
  assert.equal(g('rev-parse', 'master'), original)
  assert.equal(
    await p.locator('.file-row').filter({ hasText: '.env.local' }).locator('input').isChecked(),
    false,
  )
  console.log(
    '✓ 在主干误改后带改动创建新分支、保留草稿、仅提交暂存区、保留未跟踪和未暂存数据、敏感文件默认不选、HTML 内容转义',
  )
  await id('settings').click()
  if (await id('editor-select').count()) {
    const options = await id('editor-select').locator('option').allTextContents()
    const chosen = options.at(-1)
    await id('editor-select').selectOption({ label: chosen })
    await p.getByRole('button', { name: '保存设置' }).click()
    await ready()
    assert.equal(doc().prefs.editor, chosen)
    await id('inspect-tab').click()
    await id('current-menu').click()
    assert.ok((await id('open-editor').textContent()).includes(chosen))
    await p.keyboard.press('Escape')
    console.log('✓ 识别并记住编辑器，右键入口同步展示', options.slice(1).join('、'))
  } else await id('inspect-tab').click()
  await p.keyboard.press('Control+k')
  await p.keyboard.type('remote-only')
  await row('remote', 'origin/feature/remote-only').click()
  await id('next').click()
  await wait('dialog input[data-id=branch]')
  assert.equal(await id('branch').inputValue(), 'feature/remote-only')
  await id('confirm').click()
  await ready()
  assert.equal(g('rev-parse', '--abbrev-ref', 'feature/remote-only@{u}'), 'origin/feature/remote-only')
  assert.equal(g('branch', '--show-current'), 'fix/check-invoice')
  await p.keyboard.press('Escape')
  console.log('✓ 远程跟踪分支创建不改变当前目录')
  await row('local', 'master').click({ button: 'right' })
  await p.getByRole('button', { name: '基于此分支新建工作树' }).click()
  await id('branch').fill('feature/new-work')
  if (await id('share').isChecked()) await id('share').uncheck()
  await id('test-target').selectOption('dev')
  await id('confirm').click()
  await ready()
  const newTask = doc().works.find((w) => w.branch === 'feature/new-work')
  assert.equal(newTask.base, 'refs/heads/master')
  assert.equal(newTask.target, 'dev')
  assert.equal(newTask.back, '')
  assert.equal(g('branch', '--show-current'), 'fix/check-invoice')
  assert.deepEqual(errors, [])
  console.log('✓ 创建新任务工作树并记住 dev，活动目录保持原状')
  writeFileSync(
    join(root, '.artifacts', 'edge.json'),
    JSON.stringify({ date: new Date().toISOString(), ok: true }),
  )
} catch (error) {
  await shot('edge-failed').catch(() => {})
  console.error(error, (await p.locator('body').innerText()).slice(-900))
  process.exitCode = 1
} finally {
  await close()
}
