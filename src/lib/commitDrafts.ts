import { reactive } from 'vue'
import type { Restore, Site } from './types'

type Edits = {
  text: string
  checked: string[]
  stage: boolean
  dirty: boolean
  previewPush: boolean
  previous: string
  previousStamp: string
  aiStamp: string
}

const limit = 24
function emptyDraft(stage = false): Edits {
  return {
    text: '',
    checked: [],
    stage,
    dirty: false,
    previewPush: false,
    previous: '',
    previousStamp: '',
    aiStamp: '',
  }
}

function snapshot(draft: Edits): Edits {
  return { ...draft, checked: [...draft.checked] }
}

// 两个仓库可能保留了同一条 Git 搁置。草稿只属于当前仓库中的原工作树和分支。
export function draftKey(repo: string, path?: string, branch?: string) {
  return JSON.stringify([repo, path, branch])
}

export function createCommitDrafts() {
  const active = reactive(new Map<string, Edits>())
  const saved = new Map<string, { key: string; draft: Edits }>()
  const recordKey = (repo: string, oid: string) => JSON.stringify([repo, oid])

  function open(key: string, staged: boolean) {
    if (!active.has(key)) active.set(key, emptyDraft(staged))
    return active.get(key)!
  }
  function move(from: string, to: string) {
    const draft = active.get(from)
    if (!draft || from === to) return
    active.delete(from)
    active.set(to, draft)
  }
  function shelve(repo: string, site: Site, oid: string) {
    const key = draftKey(repo, site.path, site.branch)
    const draft = active.get(key)
    if (!draft) return
    active.delete(key)
    saved.set(recordKey(repo, oid), { key, draft: snapshot(draft) })
    if (saved.size > limit) saved.delete(saved.keys().next().value!)
  }
  function resume(repo: string, { oid, site, remove }: Restore) {
    const id = recordKey(repo, oid)
    const source = saved.get(id)
    const key = draftKey(repo, site.path, site.branch)
    const current = active.get(key)
    if (source?.key === key && !current?.dirty && !current?.text && !current?.aiStamp) {
      // 保留搁置时，后续编辑与再次取回不能修改已保存的版本。
      active.set(key, snapshot(source.draft))
    }
    if (remove) saved.delete(id)
  }
  return {
    open,
    move,
    shelve,
    resume,
    read: (key: string) => active.get(key) ?? emptyDraft(),
    remove: (key: string) => active.delete(key),
    forget: (repo: string, oid: string) => saved.delete(recordKey(repo, oid)),
  }
}
