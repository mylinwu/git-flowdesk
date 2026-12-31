/**
 * 明确指定的公开实验仓库。此测试只读取远端并执行 push --dry-run。
 * 不创建线上分支，不向远端写入提交，不发 PR。
 */
import { start } from './desktop.mjs'
import { root, git } from './git.mjs'
import { join } from 'node:path'
import { mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'
const base = join(root, '.lab', 'github-' + Date.now())
mkdirSync(base, { recursive: true })
const url = process.env.FLOWDESK_TEST_REMOTE || ''
if (!/^https:\/\/github\.com\/[a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+\.git$/.test(url)) {
  throw Error(
    '仅允许通过 FLOWDESK_TEST_REMOTE 显式指定可演练的 GitHub 空仓库 HTTPS 地址，不能包含凭据。',
  )
}
const dir = join(base, 'git-flowdesk')
const g = (...args) => git(dir, ...args)
git(base, 'clone', url, dir)
const initial = g('ls-remote', '--heads', 'origin')
if (initial !== '') {
  console.log('远端已有分支，跳过空仓库演练')
  process.exit(0)
}
g('config', 'user.name', 'FlowDesk Test')
g('config', 'user.email', 'test@example.invalid')
g('config', 'commit.gpgsign', 'false')
const { page, close, shot, errors } = await start({ repo: dir, home: join(base, 'state') })
const id = (n) => page.locator('[data-id="' + n + '"]')
try {
  await page.getByRole('button', { name: '新建任务分支' }).waitFor()
  await shot('github-empty')
  await id('fetch').click()
  await page.locator('.toast.success').first().waitFor({ timeout: 60000 })
  assert.equal(await page.locator('.toast.error').count(), 0)
  await page.getByRole('button', { name: '新建任务分支' }).click()
  await id('branch').fill('experiment/flowdesk-smoke')
  await id('confirm').click()
  await page.locator('.commit-entry').first().waitFor()
  assert.equal(g('show-ref', '--heads').split('\n').length, 1)
  assert.match(g('worktree', 'list', '--porcelain'), /experiment\/flowdesk-smoke/)
  await id('push').click()
  await page.locator('dialog .notice').waitFor({ timeout: 70000 })
  const range = await page.locator('dialog').innerText()
  assert.match(range, /origin\/experiment\/flowdesk-smoke/)
  assert.match(range, /将新建远程分支/)
  await shot('github-dry')
  await page.keyboard.press('Escape')
  const dry = g(
    'push',
    '--dry-run',
    '--porcelain',
    'origin',
    'refs/heads/experiment/flowdesk-smoke:refs/heads/experiment/flowdesk-smoke',
  )
  assert.ok(dry.includes('[new branch]'))
  assert.equal(g('ls-remote', '--heads', 'origin'), initial)
  assert.equal(errors.length, 0)
  const result = {
    date: new Date().toISOString(),
    url,
    initial: 'empty',
    fetch: true,
    read: true,
    createdLocalOnly: true,
    pushDryRun: true,
    remoteUntouched: true,
  }
  console.log(result)
  writeFileSync(join(root, '.artifacts', 'github.json'), JSON.stringify(result, null, 2))
} catch (e) {
  console.error(e, (await page.locator('body').innerText()).slice(-700))
  await shot('github-failed')
  process.exitCode = 1
} finally {
  await close()
}
