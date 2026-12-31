import { start } from './desktop.mjs'
import { resolve } from 'node:path'
import assert from 'node:assert/strict'
const home = resolve('.lab', 'look')
const { page: p, shot, errors, close } = await start({ home })
const id = (name) => p.locator('[data-id="' + name + '"]')
const wait = (sel) => p.locator(sel).first().waitFor({ state: 'visible', timeout: 60000 })
async function snap(name) {
  await p.waitForTimeout(250)
  await shot(name)
  const hidden = await p.evaluate(() =>
    Array.from(
      document.querySelectorAll(
        'button, .row, .statusbar, .titlebar,.segments,.app-shell,.pane,.popup,.diff-head,.task-entry,.d2h-wrapper',
      ),
    )
      .filter(
        (e) =>
          e.clientWidth > 0 &&
          e.scrollWidth - e.clientWidth >
            (e.matches('.pane') && e.querySelector('.resize-handle') ? 4 : 3) &&
          !e.closest('.truncate') &&
          !e.matches('.ref-link'),
      )
      .map((e) => [e.className, e.scrollWidth - e.clientWidth, e.innerText.slice(0, 50)]),
  )
  assert.deepEqual(hidden, [], name + ' 存在被意外截断的控件 ' + JSON.stringify(hidden).slice(0, 800))
}
try {
  await wait('.commit-entry,[data-id=sample],[data-id=history]')
  if (await id('sample').isVisible()) await id('sample').click()
  await wait('[data-id=history]')
  await id('history').click()
  await wait('.d2h-diff-table')
  await id('settings').click()
  await id('theme').selectOption('light')
  await id('inspect-tab').click()
  await snap('actual-light')
  await id('all-trees').click()
  await wait('.task-entry')
  await snap('actual-tasks')
  await id('settings').click()
  await id('theme').selectOption('dark')
  await id('inspect-tab').click()
  await snap('actual-dark')
  await id('all-trees').click()
  await snap('actual-tasks-dark')
  await p.setViewportSize({ width: 1010, height: 640 })
  await snap('compact-tasks')
  await id('inspect-tab').click()
  await snap('compact-dark')
  await id('settings').click()
  await id('theme').selectOption('light')
  await id('agent-settings').click()
  await snap('compact-ai')
  await id('inspect-tab').click()
  await id('work').click()
  await wait('.message-editor')
  await p.waitForTimeout(850)
  await snap('compact-work')
  await id('current-menu').click()
  await snap('compact-menu')
  await p.keyboard.press('Escape')
  await id('new-tree').click()
  await snap('compact-new')
  await p.keyboard.press('Escape')
  await id('merge').click()
  await wait('.preflight')
  await snap('compact-merge')
  await id('target').click()
  await snap('compact-picker')
  await p.keyboard.press('Escape')
  await id('inspect-tab').click()
  await id('history').click()
  await wait('.patch-view')
  await snap('compact-light')
  await p.setViewportSize({ width: 1280, height: 800 })
  await snap('medium-light')
  assert.deepEqual(errors, [])
  console.log('✓ WebView 布局与主题切换')
} catch (e) {
  console.error(e)
  await shot('layout-error')
  process.exitCode = 1
} finally {
  await close()
}
