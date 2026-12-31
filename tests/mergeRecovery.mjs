/** 双亲合并和草稿恢复都发生冲突。只允许显式启用本机 CLI，推送目标始终是本机裸仓库。 */
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { start } from './desktop.mjs'
import { git, root } from './git.mjs'

if (!process.argv.includes('--live-ai')) throw Error('请显式选择 --live-ai。此项测试会调用模型。')

const lab = join(root, '.lab', 'merge-recovery-' + Date.now())
const repo = join(lab, 'order-console')
const target = join(lab, 'test')
const server = join(lab, 'origin.git')
const g = (...args) => git(repo, ...args)
const t = (...args) => git(target, ...args)
const put = (dir, name, data) => writeFileSync(join(dir, name), data)
const read = (dir, name) => readFileSync(join(dir, name), 'utf8')
const source = 'feature/export'
const paths = ['filter.ts', 'format.ts']
const team = ['checkAccess', 'roundAmount']
const task = ['skipHidden', 'showCurrency']
const local = ['keepOrder', 'keepTrailingZeros']
const tail = '\nexport function active() {\n  return options.enabled\n}\n'
function options(...keys) {
  return (
    'export const options = { enabled: true' +
    keys.map((name) => ', ' + name + ': true').join('') +
    ' }\n' +
    tail
  )
}
mkdirSync(repo, { recursive: true })
g('init', '-b', 'master')
for (const [key, value] of Object.entries({
  'user.name': '林舟',
  'user.email': 'test@example.invalid',
  'commit.gpgsign': 'false',
  'core.autocrlf': 'false',
}))
  g('config', key, value)
for (const path of paths) put(repo, path, options())
put(repo, '.gitignore', '.env\n')
g('add', '.')
g('commit', '-m', 'feat(order): 初始化导出设置')
const master = g('rev-parse', 'HEAD')
g('switch', '-c', 'test')
paths.forEach((file, i) => put(repo, file, options(team[i])))
g('commit', '-am', 'fix(order): 检查权限并对金额取整')
const old = g('rev-parse', 'HEAD')
git(lab, 'init', '--bare', '-b', 'master', server)
g('remote', 'add', 'origin', server)
g('push', '-u', 'origin', 'test')
g('switch', '-c', source, 'master')
paths.forEach((file, i) => put(repo, file, options(task[i])))
g('commit', '-am', 'feat(order): 跳过隐藏列并展示币种')
const feature = g('rev-parse', 'HEAD')
put(repo, 'earlier.ts', 'export const earlier = true\n')
g('stash', 'push', '-u', '-m', '先前搁置的其他任务')
const existing = g('rev-parse', 'refs/stash')
put(repo, 'source-only.ts', 'export const sourceDraft = true\n')
g('worktree', 'add', target, 'test')
paths.forEach((file, i) => put(target, file, options(team[i], local[i])))
t('add', paths[0])
const suffix = 'export const pendingReview = true\n'
put(target, paths[0], read(target, paths[0]) + suffix)
put(target, 'preview.ts', 'export const preview = true\n')
put(target, '.env', 'DEMO=1\n')

const { page, shot, errors, close } = await start({ repo, home: join(lab, 'app') })
const row = (name) => page.locator('[data-type=local][data-ref="refs/heads/' + name + '"]')
const wait = (sel, timeout = 60000) => page.locator(sel).first().waitFor({ timeout, state: 'visible' })
try {
  await wait('[data-id=history]')
  await row(source).dragTo(row('test'))
  await wait('[data-id=auto-shelf]')
  await page.locator('[data-mode=push]').click()
  await wait('[data-id=auto-shelf]')
  assert.equal(await page.locator('.preflight .tags code').count(), 2)
  assert.equal(g('stash', 'list', '--format=%H'), existing)
  await page.locator('[data-id=execute-merge]').click()
  await wait('.result-card,.merge-pane .notice.error', 400000)
  const result = await page.locator('.merge-pane').innerText()
  assert.equal(await page.locator('.result-card.success').count(), 1, result)
  assert.match(result, /合并及推送已完成/)
  assert.equal(await page.locator('.answer').count(), 4, result)
  const merged = t('rev-parse', 'HEAD')
  assert.equal(t('show', '-s', '--format=%P', merged), old + ' ' + feature)
  assert.equal(git(server, 'rev-parse', 'refs/heads/test'), merged)
  assert.equal(git(server, 'rev-list', '--count', '--merges', 'test'), '1')
  for (const [i, path] of paths.entries()) {
    const published = git(server, 'show', 'test:' + path)
    const index = t('show', ':' + path)
    const localFile = read(target, path)
    for (const text of [published, index, localFile]) {
      for (const key of ['enabled', team[i], task[i]]) assert.ok(text.includes(key), text)
      assert.doesNotMatch(text, /<<<<<<<|=======|>>>>>>>/)
    }
    assert.ok(!published.includes(local[i]), published)
    assert.doesNotMatch(published + index, /pendingReview/)
    assert.equal(index.includes(local[i]), i === 0, index)
    assert.ok(localFile.includes(local[i]), localFile)
  }
  assert.ok(read(target, paths[0]).endsWith(suffix))
  assert.equal(t('status', '--porcelain'), 'MM filter.ts\n M format.ts\n?? preview.ts')
  assert.equal(read(target, '.env'), 'DEMO=1\n')
  assert.equal(read(target, 'preview.ts'), 'export const preview = true\n')
  assert.equal(git(server, 'ls-tree', 'test', '--', 'preview.ts', 'source-only.ts', '.env'), '')
  assert.equal(g('rev-parse', 'HEAD'), feature)
  assert.equal(g('rev-parse', 'master'), master)
  assert.equal(g('status', '--porcelain'), '?? source-only.ts')
  assert.equal(g('stash', 'list', '--format=%H'), existing)
  assert.doesNotMatch(g('worktree', 'list', '--porcelain'), /\.flowdesk-merge-/)
  assert.deepEqual(errors, [])
  await shot('merge-recovery')
  console.log(
    '✓ 先合并两个分支冲突，再处理两个恢复冲突。推送的唯一合并提交只含两个分支的内容，原搁置及两棵工作树的草稿均保留。',
  )
} catch (error) {
  await shot('merge-recovery-error').catch(() => {})
  console.error((await page.locator('body').innerText()).slice(-1400))
  throw error
} finally {
  await close()
}
