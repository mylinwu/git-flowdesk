import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { readFileSync, existsSync, lstatSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const useAI = process.argv.includes('--live-ai')
const live = await start()
const { page: p, dir, errors, shot, close } = live
const id = (s) => p.locator('[data-id="' + s + '"]')
const row = (name, type = 'tree') =>
  p.locator(
    '[data-type="' +
      type +
      '"][data-ref="refs/' +
      (type === 'remote' ? 'remotes/' : 'heads/') +
      name +
      '"]',
  )
const button = (name, where = p) => where.getByRole('button', { name, exact: true }).first()
const cmd = (name, where = p) => button(name, where).click()
const wait = async (sel, timeout = 38000) => {
  await p.locator(sel).first().waitFor({ state: 'visible', timeout })
}
const ready = async () => {
  await p.waitForFunction(
    () =>
      !document.querySelector(
        '.busy-inline,.statusbar .spin,dialog,.loading-box,.diff-loader .spin,.activity .spin',
      ),
    undefined,
    { timeout: 60000 },
  )
}
const clear = async () => {
  for (let i = 0; i < 4 && (await p.locator('.toast button[title="关闭通知"]').count()); i++)
    await p
      .locator('.toast button[title="关闭通知"]')
      .first()
      .click({ timeout: 800 })
      .catch(() => {})
}
const record = async (name) => {
  await clear()
  await p.waitForTimeout(200)
  await shot(name)
}
const d = p.locator('dialog')
const ctrl = (s) => p.keyboard.press('Control+' + s)
const state = () => JSON.parse(readFileSync(join(dir, 'workspace.json'), 'utf8')).repos[0]
const report = []
const log = (s) => {
  console.log(new Date().toISOString(), s)
  report.push(s)
}
const submitPlan = async () => {
  await wait('.preflight')
  assert.equal(await p.locator('.merge-pane .notice.error').count(), 0)
  assert.equal(await id('execute-merge').isEnabled(), true)
  await id('execute-merge').click()
  await wait('.result-card, .merge-pane .notice.error', 220000)
  await ready()
  assert.equal(
    await p.locator('.result-card.success').count(),
    1,
    (await p.locator('.merge-pane').innerText()).slice(0, 800),
  )
}
const begin = Date.now()
console.log('home', dir)
try {
  await wait('[data-id=sample]')
  await record('native-welcome')
  await id('sample').click()
  await wait('.task-entry', 120000)
  assert.equal(await p.locator('.task-entry').count(), 3)
  await record('native-tasks')
  await id('inspect-tab').click()
  await wait('.d2h-code-line-ctn', 120000)
  const repo = state()
  const cwd = repo.root
  const order = repo.works.find((w) => w.branch === 'wt/export-columns').path
  const login = repo.works.find((w) => w.branch === 'fix/login-timeout').path
  const g = (...args) => git(cwd, ...args)
  assert.ok(lstatSync(join(order, 'node_modules')).isSymbolicLink())
  assert.equal(g('branch', '--show-current'), 'master')
  const originalMaster = g('rev-parse', 'master')
  assert.ok(
    g('remote', 'get-url', 'origin').replaceAll('\\', '/').startsWith(dir.replaceAll('\\', '/')),
  )
  assert.equal(await p.locator('.ref-row.tree').count(), 3)
  assert.equal(await p.locator('.commit-entry').count(), 5)
  assert.ok(await p.locator('.patch-view.split .hljs-keyword').count())
  await record('native-history')
  await id('inline').click()
  await wait('.patch-view:not(.split) .d2h-diff-table')
  await record('native-inline')
  await id('split').click()
  await p.locator('.commit-entry').nth(1).click()
  await wait('.patch-view .d2h-diff-table')
  assert.ok((await p.locator('.summary').innerText()).includes('增加订单导出入口'))
  await p.locator('.commit-entry').first().click()
  await wait('.patch-view.split .d2h-diff-table')
  await ctrl('k')
  await p.keyboard.type('login-timeout')
  assert.equal(await p.locator('.ref-row.tree').count(), 1)
  await p.keyboard.press('Escape')
  log('本地练习仓库、真实 Git 历史、双栏和统一差异、搜索')
  await row('wt/export-columns').click({ button: 'right' })
  await wait('.context-menu')
  await record('native-menu')
  await cmd('工作树与合回设置', p.locator('.context-menu'))
  await wait('dialog')
  assert.equal(await id('back').inputValue(), 'feature/order-export')
  await record('native-info')
  await p.keyboard.press('Escape')
  await id('work').click()
  await wait('.message-editor')
  await ready()
  assert.equal(await p.locator('.file-row input:checked').count(), 3)
  await id('message').fill('fix: 临时草稿')
  await p.locator('.file-row input').last().uncheck()
  await row('fix/login-timeout').click()
  await wait('.commit-entry')
  await row('wt/export-columns').click()
  await wait('.message-editor')
  assert.equal(await id('message').inputValue(), 'fix: 临时草稿')
  assert.equal(await p.locator('.file-row input:checked').count(), 2)
  await p.locator('.file-row input').last().check()
  await id('message').fill('')
  await ready()
  await record('native-changes')
  const before = g('rev-parse', 'wt/export-columns')
  if (useAI) {
    await id('ai').click()
    await wait('.message-editor .spin')
    assert.equal(await d.count(), 0)
    await p.waitForFunction(
      () =>
        document.querySelector('textarea[data-id=message]')?.value ||
        document.querySelector('.toast.error'),
      undefined,
      { timeout: 210000 },
    )
    const text = await id('message').inputValue()
    assert.match(text, /^[a-z]+(\(.+\))?!?: .+/)
    assert.equal(g('rev-parse', 'wt/export-columns'), before)
    await id('list-view').click()
    await id('tree-view').click()
    assert.equal(await id('keep-draft').count(), 0)
    const group = p.locator('[data-folder="tests"] input')
    await group.uncheck()
    await wait('[data-id=keep-draft]')
    assert.equal(await id('commit').isDisabled(), true)
    await ctrl('Enter')
    assert.equal(g('rev-parse', 'wt/export-columns'), before)
    await group.check()
    assert.equal(await id('keep-draft').count(), 0)
    assert.equal(await id('message').inputValue(), text)
    await ready()
    log('Codex 根据实际选择生成 ' + text.split('\n')[0])
  } else await id('message').fill('feat(order): 传递当前视图并补充金额格式化')
  await record('native-draft')
  await id('commit').click()
  await wait('.commit-entry')
  await ready()
  const current = g('rev-parse', 'wt/export-columns')
  assert.notEqual(current, before)
  assert.equal(git(order, 'status', '--porcelain'), '')
  assert.equal(g('rev-parse', 'master'), originalMaster)
  log('切换保留选区与草稿，提交不切换主工作树')
  await id('next').click()
  await wait('.preflight')
  await record('native-preview')
  assert.match(await id('target').innerText(), /feature\/order-export/)
  await submitPlan()
  assert.equal(g('rev-parse', 'feature/order-export'), current)
  assert.equal(g('rev-parse', 'origin/feature/order-export') === current, false)
  await record('native-done')
  log('临时分支合回来源，远程未变')
  await row('wt/export-columns').click({ button: 'right' })
  await cmd('清理工作树…', p.locator('.context-menu'))
  await wait('dialog .notice')
  await record('native-clean')
  assert.equal(await d.locator('.notice.safe').count(), 1)
  await id('confirm').click()
  await ready()
  assert.equal(existsSync(order), false)
  assert.equal(g('rev-parse', 'wt/export-columns'), current)
  assert.ok(existsSync(join(cwd, 'node_modules/.example')))
  log('清理受管工作树后分支和共享依赖保留')
  await row('feature/order-export', 'local').click()
  await wait('.commit-entry')
  await id('push').click()
  await wait('dialog .notice')
  await record('native-sync')
  await id('confirm').click()
  await ready()
  assert.equal(g('rev-parse', 'origin/feature/order-export'), current)
  await id('fetch').click()
  await ready()
  await id('pull').click()
  await wait('dialog .notice')
  assert.match(await d.innerText(), /已经同步/)
  await p.keyboard.press('Escape')
  log('预览并推送本地练习远程，Fetch，Pull 无需重复')
  await row('prod', 'local').click({ button: 'right' })
  await p.locator('.context-menu button').filter({ hasText: '新建合并请求' }).click()
  await wait('[data-id=target]')
  assert.match(await id('target').innerText(), /prod/)
  assert.equal(await p.locator('.source-item').count(), 0)
  await p.keyboard.press('Escape')
  await id('inspect-tab').click()
  log('右键生产分支自动设为目标，没有默认勾选任何来源')
  await row('feature/team-filter', 'local').dragTo(row('test', 'local'))
  await wait('.preflight')
  assert.match(await id('target').innerText(), /test/)
  await id('source').click()
  await p.locator('[data-option="refs/heads/fix/price-rounding"]').click()
  await wait('.preflight')
  assert.equal(await p.locator('.source-item').count(), 2)
  await record('native-multiple')
  await submitPlan()
  for (const s of ['feature/team-filter', 'fix/price-rounding'])
    g('merge-base', '--is-ancestor', s, 'test')
  log('拖放预检及多来源合并')
  await id('new-tree').click()
  await wait('dialog')
  await p.locator('[data-kind="temp"]').click()
  await id('base').selectOption('refs/heads/feature/team-filter')
  await id('branch').fill('wt/native-check')
  await id('title').fill('清理保护测试')
  await record('native-new')
  await id('confirm').click()
  await wait('[data-ref="refs/heads/wt/native-check"].tree')
  await ready()
  const temp = state().works.find((w) => w.branch === 'wt/native-check')
  assert.equal(temp.back, 'feature/team-filter')
  assert.ok(temp.shared)
  writeFileSync(join(temp.path, '.env.local'), 'TEST=only\n')
  await row('wt/native-check').click({ button: 'right' })
  await cmd('清理工作树…', p.locator('.context-menu'))
  await wait('dialog .notice.error')
  assert.match(await d.innerText(), /\.env\.local/)
  assert.equal(await id('confirm').count(), 0)
  await record('native-blocked')
  await p.keyboard.press('Escape')
  log('创建新工作树，阻止丢失被忽略的本地文件')
  await id('settings').click()
  await id('agent-settings').click()
  await wait('.agent-grid')
  await p.locator('.preferences .text-btn .spin').waitFor({ state: 'hidden', timeout: 30000 })
  await record('native-ai')
  const info = await p.locator('.agent-grid').innerText()
  console.log('AI tools', info)
  if (useAI) assert.ok(info.match(/Codex CLI\s*已登录/))
  await id('remote-settings').click()
  await wait('.remote-item')
  await id('records').click()
  await wait('.history-item')
  await record('native-log')
  log('AI 配置与操作记录')
  await row('fix/login-timeout').click()
  await wait('[data-id=next]')
  await id('next').click()
  await wait('.preflight')
  await record('native-conflicts')
  assert.equal(await p.locator('.preflight .tags code').count(), 2)
  const oldFix = g('rev-parse', 'fix/login-timeout')
  if (useAI) {
    await id('execute-merge').click()
    await wait('.running-block')
    await cmd('后台继续')
    await row('dev', 'local').click()
    await wait('.commit-entry')
    await id('merge-tab').click()
    await wait('.log-step .lucide-sparkles,.running-block .lucide-loader-circle,.notice.error')
    await p.locator('.log-step').filter({ hasText: '正在处理' }).first().waitFor({ timeout: 70000 })
    await record('native-resolving')
    await wait('.result-card, .merge-pane .notice.error', 230000)
    await ready()
    await record('native-resolved')
    assert.ok(
      await p.locator('.result-card.success').count(),
      await p.locator('.merge-pane').innerText(),
    )
    assert.equal(await p.locator('.answer').count(), 2)
    assert.notEqual(g('rev-parse', 'fix/login-timeout'), oldFix)
    const a = readFileSync(join(login, 'src/session.ts'), 'utf8')
    const b = readFileSync(join(login, 'src/guard.ts'), 'utf8')
    for (let s of ['clearToken', 'clearUserCache', 'redirectToLoginOnce']) assert.ok(a.includes(s), a)
    for (let s of ['30', 'audit', 'redirectOnce']) assert.ok(b.includes(s), b)
    assert.ok(!a.includes('<<<<<<<') && !b.includes('<<<<<<<'))
    g('merge-base', '--is-ancestor', 'master', 'fix/login-timeout')
    log('Codex CLI 批量解决两文件冲突，自动完成，无需逐项确认，后台继续和结果核验')
  } else {
    await id('execute-merge').click()
    await wait('.running-block')
    await id('stop').click()
    await wait('.merge-pane .notice.error')
    assert.equal(g('rev-parse', 'fix/login-timeout'), oldFix)
    log('合并取消后目标未变')
  }
  assert.equal(g('branch', '--show-current'), 'master')
  assert.equal(g('rev-parse', 'master'), originalMaster)
  assert.equal(g('worktree', 'list', '--porcelain').includes('.flowdesk-merge-'), false)
  assert.equal(g('status', '--porcelain'), '')
  assert.equal(errors.length, 0, errors.join('\n'))
  log('主工作树、主干指针及隔离目录全部复核通过')
  console.log('seconds', (Date.now() - begin) / 1000)
  writeFileSync(
    join(root, '.artifacts', useAI ? 'native-live.json' : 'native-local.json'),
    JSON.stringify({ date: new Date().toISOString(), report, errors }, null, 2),
  )
} catch (e) {
  await shot('native-failed').catch(() => {})
  console.error(e, (await p.locator('body').innerText()).slice(-950))
  process.exitCode = 1
} finally {
  await close()
}
