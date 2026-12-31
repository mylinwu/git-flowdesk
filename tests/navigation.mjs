import { start } from './desktop.mjs'
import { git } from './git.mjs'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const { page: p, shot, errors, close, dir } = await start()
const id = (s) => p.locator('[data-id="' + s + '"]')
const press = (key) => p.keyboard.press(key)
const wait = (sel) => p.locator(sel).first().waitFor({ state: 'visible', timeout: 75000 })
const view = () => wait('[data-id=comparison] .d2h-diff-table')
const card = (name) => p.locator('[data-task="' + name + '"]')
const row = (name) => p.locator('[data-type=tree][data-ref="refs/heads/' + name + '"]')
const record = async (name) => {
  for (const button of await p.locator('.toast button[title="关闭通知"]').all())
    await button.click({ timeout: 600 }).catch(() => {})
  await p.waitForTimeout(170)
  await shot(name)
}
const layout = async () => {
  const clipped = await p.evaluate(() =>
    Array.from(
      document.querySelectorAll(
        '.app-shell,.titlebar,.task-entry,.pair,.file-box,.stages-road,.quick-frame,.result,.panel-nav,.scope,.diff-toolbar,.change-card,.diff-head,.command-bar,button:not(.truncate)',
      ),
    )
      .filter(
        (e) =>
          e.clientWidth > 0 &&
          e.scrollWidth - e.clientWidth > 3 &&
          !e.closest('.truncate') &&
          !e.matches('.ref-link'),
      )
      .map((e) => [e.className, e.innerText.slice(0, 50), e.scrollWidth - e.clientWidth]),
  )
  assert.deepEqual(clipped, [])
}
try {
  await wait('[data-id=sample]')
  await id('sample').click()
  await wait('.task-entry')
  const repo = JSON.parse(readFileSync(join(dir, 'workspace.json'), 'utf8')).repos[0]
  const main = repo.root,
    name = 'wt/export-columns',
    fix = 'fix/login-timeout',
    parent = 'feature/order-export'
  const before = git(main, 'show-ref', '--heads')
  const tree = repo.works.find((w) => w.branch === name).path
  const dirty = git(tree, 'status', '--porcelain')
  await wait('.activity .commit-entry')
  await record('journey-board')
  await layout()
  assert.equal(await card(name).locator('.stages-road .next').innerText(), '提交')
  await card(name).locator('.secondary').click()
  await id('message').fill('feat(order): 切换工作树后继续编辑')
  await p.locator('.file-row input').last().uncheck()
  await press('Control+p')
  await wait('.quick[open]')
  await record('journey-quick')
  await layout()
  await p.locator('.quick-input input').fill('登录超时')
  assert.equal(await p.locator('.result').count(), 1)
  await press('Enter')
  await wait('.activity .commit-entry')
  const previousSize = await p.evaluate(() => ({ width: innerWidth, height: innerHeight }))
  await p.setViewportSize({ width: 1010, height: 640 })
  await layout()
  for (const action of ['back-nav', 'forward-nav', 'quick-open'])
    assert.ok(await id(action).isVisible(), '窄窗口应保留导航按钮 ' + action)
  await p.locator('.window-buttons button[title="关闭"]').click({ trial: true })
  await id('back-nav').click()
  await wait('.message-editor')
  assert.match(await id('message').inputValue(), /继续编辑/)
  assert.equal(await p.locator('.file-row input:checked').count(), 2)
  await id('forward-nav').click()
  await wait('.activity .commit-entry')
  assert.equal(await p.locator('.activity h2').innerText(), fix)
  await p.setViewportSize(previousSize)
  await press('Alt+ArrowLeft')
  await wait('.message-editor')
  await id('quick-open').click()
  await p.locator('.quick-input input').fill('wt/export-columns')
  const matches = await p.locator('.result').evaluateAll((rows) => rows.map((r) => r.dataset.command))
  assert.equal(matches.length, 2)
  assert.ok(matches[0].startsWith('tree:'))
  assert.equal(matches[1], 'refs/remotes/origin/wt/export-columns')
  await press('Escape')
  await row(name).click({ button: 'right' })
  await id('compare-branches').click()
  await view()
  assert.match(await p.locator('.pair').innerText(), /feature\/order-export/)
  await record('journey-compare')
  await layout()
  const first = await p.locator('.compare [aria-current=true]').getAttribute('data-file')
  await press('Alt+ArrowDown')
  await view()
  assert.notEqual(await p.locator('.compare [aria-current=true]').getAttribute('data-file'), first)
  await id('compare-filter').click()
  await p.locator('.file-box input').fill('columns.ts')
  assert.equal(await p.locator('.compare .file-row').count(), 1)
  await press('Escape')
  await id('compare-flip').click()
  await wait('.compare .compact-empty')
  await id('compare-tips').click()
  await view()
  await p.locator('.branch-pick').first().locator('.trigger').click()
  await p.locator('.options input').fill('master')
  await press('Enter')
  await view()
  assert.equal(await id('compare-merge').count(), 0)
  await id('compare-fork').click()
  await view()
  await press('Escape')
  await wait('.message-editor')
  await press('Control+Shift+p')
  await wait('.quick[open]')
  await p.locator('.quick-input input').fill('> diff')
  await press('Enter')
  await view()
  await id('compare-merge').click()
  await wait('.preflight')
  assert.equal(
    await id('target')
      .innerText()
      .then((s) => s.includes(parent)),
    true,
  )
  await id('preview-diff').click()
  await view()
  await record('journey-impact')
  await layout()
  await p.setViewportSize({ width: 1010, height: 640 })
  await layout()
  await record('journey-compact')
  await id('compare-back').click()
  await wait('.preflight')
  await id('trees-tab').click()
  await card(fix).locator('.secondary').click()
  await wait('.preflight .tags code')
  await p.locator('.preflight .tags button').last().click()
  await view()
  await wait('.compare .notice.caution')
  assert.ok((await p.locator('.compare [aria-current=true]').innerText()).includes('冲突'))
  await layout()
  await press('Escape')
  await wait('.preflight .tags code')
  assert.equal(git(main, 'show-ref', '--heads'), before)
  assert.equal(git(tree, 'status', '--porcelain'), dirty)
  assert.equal(git(main, 'branch', '--show-current'), 'master')
  console.log(
    '✓ 任务进度、快速搜索去重、草稿和前进后退、双向分支比较、冲突预览，所有分支与未提交改动均保持不变',
  )
  assert.deepEqual(errors, [])
} catch (e) {
  await shot('journey-failed').catch(() => {})
  console.error(e, (await p.locator('body').innerText()).slice(-680))
  throw e
} finally {
  await close()
}
