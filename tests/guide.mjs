/** 只读取项目自带静态文件，使用临时浏览器上下文检查离线导览。 */
import { chromium } from 'playwright-core'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import { root } from './git.mjs'

const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
const guide = process.argv.includes('--release')
  ? join(root, 'release', version, 'FlowDesk-实机导览.html')
  : join(root, 'docs', '实机导览.html')
const context = await chromium.launchPersistentContext(join(root, '.lab', 'guide-' + Date.now()), {
  channel: 'msedge',
  headless: true,
  offline: true,
  viewport: { width: 1400, height: 854 },
  colorScheme: 'light',
})
try {
  const page = context.pages()[0]
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('requestfailed', (r) => errors.push(r.url().slice(0, 80)))
  await page.goto(pathToFileURL(guide).href)
  const steps = await page.locator('nav button').count()
  assert.equal(steps, 10)
  async function inspect() {
    await page.locator('#screen').evaluate((e) => e.decode())
    const data = await page.evaluate(() => ({
      loaded: document.querySelector('#screen').naturalWidth,
      badWidth: document.documentElement.scrollWidth > innerWidth + 1,
      active: document.querySelectorAll('[aria-current=step]').length,
      inline: document.querySelector('#screen').src.startsWith('data:image/png;base64,'),
    }))
    assert.ok(data.loaded >= 1000)
    assert.equal(data.badWidth, false)
    assert.equal(data.active, 1)
    assert.equal(data.inline, process.argv.includes('--release'))
  }
  await inspect()
  await page.screenshot({ path: join(root, '.artifacts', 'guide.png') })
  for (let i = 1; i < steps; i++) {
    await page.keyboard.press('ArrowRight')
    await inspect()
    assert.match(
      await page.locator('#number').textContent(),
      new RegExp('^' + String(i + 1).padStart(2, '0')),
    )
  }
  await page.locator('#next').click()
  assert.match(await page.locator('#headline').textContent(), /哪些任务/)
  await page.locator('#preview').click()
  await page.locator('dialog[open] img').evaluate((e) => e.decode())
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('dialog[open]').count(), 0)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.locator('nav button').nth(6).click()
  await inspect()
  await page.screenshot({ path: join(root, '.artifacts', 'guide-mobile.png') })
  assert.deepEqual(errors, [])
  console.log('✓ 10 个离线画面均通过，支持键盘、原图缩放、浅色 / 深色、窄屏。', guide)
} finally {
  await context.close()
}
