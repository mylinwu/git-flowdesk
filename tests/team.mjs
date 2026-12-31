/** 使用两个独立克隆和本机 bare 远程，验证另一名开发者在预览后继续推送。 */
import { start } from './desktop.mjs'
import { git, root } from './git.mjs'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const base = join(root, '.lab', 'team-' + Date.now())
const repo = join(base, '甲方项目')
const other = join(base, '同事')
const server = join(base, '共享远程.git')
const tree = join(base, '联调 工作树')
const g = (...args) => git(repo, ...args)
function identity(dir, who) {
  for (const [k, v] of [
    ['user.name', who],
    ['user.email', 'test@example.invalid'],
    ['commit.gpgSign', 'false'],
    ['core.autocrlf', 'false'],
  ]) {
    git(dir, 'config', k, v)
  }
}
function change(dir, name, msg) {
  writeFileSync(join(dir, name), msg + '\n')
  git(dir, 'add', '--', name)
  git(dir, 'commit', '-m', msg)
  return git(dir, 'rev-parse', 'HEAD')
}
mkdirSync(repo, { recursive: true })
g('init', '-b', 'master')
identity(repo, '张工')
const main = change(repo, 'initial.txt', 'chore: 初始框架')
g('branch', 'test')
git(base, 'init', '--bare', '-b', 'master', server)
g('remote', 'add', 'origin', server)
g('push', '-u', 'origin', '--all')
git(base, 'clone', server, other)
identity(other, '李工')
git(other, 'switch', 'test')
g('worktree', 'add', tree, 'test')
const local = change(tree, 'invoice.txt', 'feat: 增加发票列表')
const untouched = '只在主目录保留的工作内容\n'
writeFileSync(join(repo, '未保存到 Git.txt'), untouched)
const { page: p, errors, shot, close } = await start({ repo, home: join(base, 'home') })
const id = (name) => p.locator('[data-id="' + name + '"]')
const wait = (s) => p.locator(s).first().waitFor({ state: 'visible', timeout: 45000 })
const button = (name) => p.getByRole('button', { name, exact: true }).first()
const ready = () =>
  p.waitForFunction(
    () => !document.querySelector('dialog,.busy-inline,.statusbar .spin,.loading-box,.activity .spin'),
    undefined,
    { timeout: 60000 },
  )
const tip = () => git(server, 'rev-parse', 'refs/heads/test')
const verifyUntouched = () => {
  assert.equal(g('branch', '--show-current'), 'master')
  assert.equal(g('rev-parse', 'master'), main)
  assert.equal(readFileSync(join(repo, '未保存到 Git.txt'), 'utf8'), untouched)
  assert.equal(
    g('worktree', 'list', '--porcelain')
      .split('\n')
      .filter((l) => l.startsWith('worktree ')).length,
    2,
  )
}
try {
  await wait('.task-entry')
  await ready()
  await p.locator('.ref-row.tree[data-ref="refs/heads/test"]').click()
  await wait('.commit-entry')
  await id('push').click()
  await wait('dialog .notice.safe')
  assert.ok(await id('confirm').isEnabled())
  const remote = change(other, 'user.txt', 'feat: 添加收件信息')
  git(other, 'push', 'origin', 'test')
  await id('confirm').click()
  await wait('dialog .notice.error')
  assert.match(await p.locator('dialog .notice.error').innerText(), /远端在确认后有变化/)
  assert.equal(tip(), remote)
  assert.equal(g('rev-parse', 'test'), local)
  verifyUntouched()
  console.log('✓ 预览后远端有新提交，停止旧推送，两个开发者的版本都保留')
  await button('重新预检').click()
  await button('预检分支合并').waitFor({ timeout: 45000 })
  await shot('team-diverged')
  await button('预检分支合并').click()
  await wait('.preflight')
  assert.match(await p.locator('.source-item').innerText(), /origin\/test/)
  assert.equal(
    await id('target')
      .innerText()
      .then((t) => t.trim().split(/\s/)[0]),
    'test',
  )
  await id('execute-merge').click()
  await wait('.result-card.success')
  await ready()
  const combined = g('rev-parse', 'test')
  assert.equal(g('show', '-s', '--format=%P', combined), local + ' ' + remote)
  assert.equal(git(tree, 'status', '--porcelain'), '')
  assert.equal(tip(), remote)
  verifyUntouched()
  console.log('✓ 分叉引导完成双亲合并，已检出的 test 目录同步更新，用户主目录未变')
  await id('push').click()
  await wait('dialog .notice.safe')
  await id('confirm').click()
  await ready()
  assert.equal(tip(), combined)
  const newer = change(other, 'price.txt', 'fix: 修复金额精度')
  git(other, 'fetch', 'origin', 'test')
  git(other, 'merge', '--no-edit', 'origin/test')
  git(other, 'push', 'origin', 'test')
  assert.notEqual(tip(), newer)
  await id('pull').click()
  await wait('dialog .notice.safe')
  await id('confirm').click()
  await ready()
  assert.equal(g('rev-parse', 'test'), tip())
  assert.equal(readFileSync(join(tree, 'price.txt'), 'utf8'), 'fix: 修复金额精度\n')
  verifyUntouched()
  assert.deepEqual(errors, [])
  console.log('✓ 普通 Push 成功，下一次 Pull 快进到同事的更新，所有工作树及主干正确')
} catch (e) {
  console.error(e, (await p.locator('body').innerText()).slice(-1250))
  await shot('team-failed')
  process.exitCode = 1
} finally {
  await close()
}
