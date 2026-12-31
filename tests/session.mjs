import { start } from './desktop.mjs'
import { root, git } from './git.mjs'
import { readFileSync, writeFileSync, unlinkSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const home = join(root, '.lab', 'session-' + Date.now())
const data = () => JSON.parse(readFileSync(join(home, 'workspace.json'), 'utf8'))
let repo, linked
async function visit(path, run) {
  const { page: p, shot, close, errors } = await start({ home, repo: path })
  const id = (k) => p.locator('[data-id="' + k + '"]')
  const ready = () =>
    p.waitForFunction(
      () =>
        !!document.querySelector('[data-id="fetch"]:enabled') &&
        !document.querySelector(
          '.busy-inline,.statusbar .spin,.activity .spin,dialog,.loading-box,.welcome .spin',
        ),
      undefined,
      { timeout: 72000 },
    )
  const row = (name) => p.locator('.ref-row[data-type="tree"][data-ref="refs/heads/' + name + '"]')
  try {
    await run({ p, shot, ready, id, row })
    assert.deepEqual(errors, [])
  } catch (e) {
    console.error(e)
    await shot('session-failed').catch(() => {})
    console.error((await p.locator('body').innerText()).slice(-940))
    throw e
  } finally {
    await close()
  }
}
await visit(undefined, async ({ p, ready, id, row }) => {
  await id('sample').click()
  await row('wt/export-columns').waitFor({ timeout: 70000 })
  await ready()
  repo = data().repos[0]
  linked = repo.works.find((w) => w.branch === 'fix/login-timeout')
  assert.ok(existsSync(join(linked.path, 'node_modules/.example')))
  await row('fix/login-timeout').click()
  await ready()
  await id('all-trees').click()
  await p.locator('.task-entry').first().waitFor()
  await ready()
})
await visit(undefined, async ({ p, ready, id, row, shot }) => {
  await p.locator('.task-entry').first().waitFor()
  assert.ok(await row('fix/login-timeout').evaluate((e) => e.classList.contains('selected')))
  console.log('✓ 再次打开时恢复任务和总览')
  const lock = join(linked.path, 'pnpm-lock.yaml')
  assert.equal(existsSync(lock), false)
  writeFileSync(lock, 'lockfileVersion: 9\n')
  await id('refresh').click()
  await row('fix/login-timeout').getByText('检查依赖').waitFor()
  await ready()
  await p
    .locator('.task-entry')
    .filter({ hasText: 'fix/login-timeout' })
    .getByText('依赖共享需检查')
    .click()
  assert.match(await p.locator('dialog').innerText(), /pnpm-lock.yaml/)
  await id('share').uncheck()
  await shot('session-dependencies')
  await id('confirm').click()
  await ready()
  assert.equal(existsSync(join(linked.path, 'node_modules')), false)
  assert.equal(existsSync(join(repo.root, 'node_modules/.example')), true)
  unlinkSync(lock)
  await row('fix/login-timeout').click({ button: 'right' })
  await p.getByRole('button', { name: '工作树与合回设置' }).click()
  await id('share').check()
  await id('confirm').click()
  await ready()
  assert.equal(existsSync(join(linked.path, 'node_modules/.example')), true)
  console.log('✓ 锁文件漂移提示、断开共享、依赖源保留、重新关联')
  await id('repos').click()
  await id('forget').first().click()
  await id('sample').waitFor()
  assert.equal(data().repos.length, 0)
  assert.equal(git(linked.path, 'branch', '--show-current'), linked.branch)
  assert.equal(existsSync(join(linked.path, 'node_modules/.example')), true)
})
await visit(join(linked.path, 'src'), async ({ p, ready, id, row }) => {
  await row('fix/login-timeout').waitFor()
  await ready()
  assert.ok(await row('fix/login-timeout').evaluate((e) => e.classList.contains('selected')))
  assert.equal(data().repos[0].id, repo.id)
  assert.equal(data().repos[0].works.find((w) => w.branch === linked.branch)?.shared, linked.shared)
  console.log('✓ 从最近列表移除不丢关联，--repo 指向工作树子目录可重新定位')
  await id('repos').click()
  await id('create-sample').click()
  await p.waitForFunction(
    () => document.querySelector('.toast.success')?.textContent.includes('练习仓库'),
    undefined,
    { timeout: 75000 },
  )
  await ready()
  const next = data().repos[0]
  assert.notEqual(next.id, repo.id)
  assert.equal(data().repos.length, 2)
  await id('repos').click()
  await p.locator('.recent-row').filter({ hasText: repo.root }).getByTitle(repo.root).click()
  await ready()
  assert.equal(data().current, repo.id)
  assert.ok(await row('fix/login-timeout').evaluate((e) => e.classList.contains('selected')))
  console.log('✓ 两个同名仓库通过完整路径区分，各自保持任务与设置')
})
writeFileSync(
  join(root, '.artifacts', 'session.json'),
  JSON.stringify({ date: new Date().toISOString(), ok: true }),
)
