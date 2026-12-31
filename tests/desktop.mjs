import { spawn } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { setTimeout as delay } from 'node:timers/promises'
import { createServer } from 'node:net'
import { resolve, join } from 'node:path'
import { chromium } from 'playwright-core'
import { root } from './git.mjs'

async function port() {
  const server = createServer()
  await new Promise((resolve, reject) => server.listen(0, '127.0.0.1', resolve).on('error', reject))
  const n = server.address().port
  await new Promise((resolve) => server.close(resolve))
  return n
}
export async function start({ repo, home, exe, timeout = 45000 } = {}) {
  const dir = resolve(home || join(root, '.lab', 'ui-' + Date.now()))
  mkdirSync(dir, { recursive: true })
  const n = await port()
  const binary =
    exe ||
    process.env.FLOWDESK_TEST_BINARY ||
    join(root, 'src-tauri', 'target', 'debug', 'flowdesk.exe')
  const child = spawn(binary, repo ? ['--repo', resolve(repo)] : [], {
    windowsHide: true,
    cwd: root,
    env: {
      ...process.env,
      FLOWDESK_HOME: dir,
      WEBVIEW2_USER_DATA_FOLDER: join(dir, 'webview'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        '--remote-debugging-address=127.0.0.1 --remote-debugging-port=' + n,
    },
  })
  const errors = []
  child.stdout.on('data', (v) => {
    if (process.env.VERBOSE) process.stdout.write(v)
  })
  child.stderr.on('data', (v) => {
    if (process.env.VERBOSE || v.toString().includes('panicked')) process.stderr.write(v)
  })
  child.on('error', (e) => errors.push(String(e)))
  let browser, page
  let lastConnectionError = '尚未连接'
  const addr = 'http://127.0.0.1:' + n
  const end = Date.now() + timeout
  try {
    while (Date.now() < end) {
      if (child.exitCode !== null || errors.length)
        throw Error('程序异常退出 ' + child.exitCode + ' ' + errors.join(' '))
      if (!browser) {
        try {
          const ready = await fetch(addr + '/json/version', { signal: AbortSignal.timeout(1000) })
          if (!ready.ok) throw Error('HTTP ' + ready.status)
          browser = await chromium.connectOverCDP(addr, { timeout: 3000 })
        } catch (error) {
          lastConnectionError = error.cause?.code || error.message.split('\n')[0]
          await delay(120)
          continue
        }
      }
      page = browser
        .contexts()
        .flatMap((c) => c.pages())
        .find((p) => p.url().includes('127.0.0.1:15173') || p.url().includes('tauri.localhost'))
      if (page) break
      await delay(140)
    }
    if (!browser)
      throw Error(
        '无法连接 WebView2 测试端口（' +
          lastConnectionError +
          '）。请确认已安装运行时，并以普通用户权限运行桌面测试。',
      )
    if (!page) throw Error('已连接 WebView2，但未找到 FlowDesk 页面。')
    page.on('pageerror', (e) => {
      errors.push(e.message)
      console.error('webview', e)
    })
    page.on('console', (m) => {
      if (['warning', 'error'].includes(m.type())) console.error('console', m.text().slice(0, 600))
    })
    page.setDefaultTimeout(25000)
    await page.locator('[data-app]').waitFor({ timeout })
    const shot = async (name) => {
      const path = resolve(root, '.artifacts', name + '.png')
      await page.evaluate(() => document.fonts.ready.then(() => true))
      await page.mouse.move(1, 1)
      await page.screenshot({ path, animations: 'disabled', timeout: 20000 })
      return path
    }
    const close = async () => {
      const before = errors.length
      try {
        await page
          .waitForFunction(
            () => !document.querySelector('.welcome .spin, .busy-inline, [data-id="fetch"]:disabled'),
            undefined,
            { timeout: 12000 },
          )
          .catch(() => {})
        if (await page.locator('dialog[open]').count()) await page.keyboard.press('Escape')
        await page.locator('button[title="关闭"]').first().click({ timeout: 1800 })
      } catch {}
      for (let i = 0; child.exitCode === null && i < 48; i++) await delay(125)
      await browser.close().catch(() => {})
      if (child.exitCode === null) {
        child.kill()
        throw Error('点击关闭后桌面程序未正常退出。' + errors.slice(before).join(' '))
      }
      if (child.exitCode !== 0 || before !== errors.length)
        throw Error('应用关闭异常 ' + child.exitCode + ' ' + errors.slice(before).join(' '))
      console.log('✓ 关闭窗口后进程正常退出')
    }
    return { child, browser, page, dir, errors, shot, close }
  } catch (e) {
    if (page)
      console.log(
        (
          await page
            .locator('body')
            .innerText()
            .catch(() => '')
        ).slice(0, 1000),
      )
    if (browser) await browser.close().catch(() => {})
    if (child.exitCode === null) child.kill()
    throw e
  }
}
