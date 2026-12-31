<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  Archive,
  ArchiveRestore,
  CheckCircle2,
  ChevronRight,
  GitBranch,
  LoaderCircle,
  RefreshCw,
  Trash2,
  TriangleAlert,
  ArrowRight,
} from '@lucide/vue'
import { rpc } from '../lib/api'
import {
  choose,
  desk,
  fail,
  notify,
  refresh,
  trees,
  write,
  shelveDraft,
  forgetShelvedDraft,
} from '../lib/desk'
import { startRecovery } from '../lib/merge'
import { oidShort, shortDate, userError } from '../lib/format'
import type { StashEntry, Work } from '../lib/types'
import StashDetail from '../components/StashDetail.vue'

const records = ref<StashEntry[]>([])
const include = ref(true)
const note = ref('')
const expanded = ref('')
const remove = ref(false)
const deleting = ref('')
const work = ref<Work>()
const loading = ref(true)
const checking = ref(false)
const issue = ref('')
const problem = ref('')
const validTrees = computed(() => trees.value.filter((e) => e.tree?.branch && !e.tree.missing && e.oid))
const target = computed(() => validTrees.value.find((e) => e.tree?.path === desk.stashPath))
const site = computed(() => {
  const t = target.value?.tree,
    w = work.value
  return t && w && w.branch === t.branch && w.oid === t.oid
    ? { path: t.path, branch: w.branch, stamp: w.stamp }
    : undefined
})
const locked = computed(() => !!desk.busy || desk.refreshing || checking.value)
const blocked = computed(() =>
  target.value?.tree?.locked ? '工作树已锁定，请先解锁。' : work.value?.busy || '',
)
const files = computed(() => work.value?.files || [])
const tracked = computed(() => files.value.filter((f) => f.work !== '?' || !!f.stage))
const others = computed(() => files.value.length - tracked.value.length)
const staged = computed(() => files.value.filter((f) => f.stage).length)
const changes = computed(() => (include.value ? files.value : tracked.value))
const sensitive = computed(() => changes.value.some((f) => f.sensitive))
const keyOf = (entry: StashEntry) => entry.oid + ':' + entry.slot
function expand(entry?: StashEntry) {
  expanded.value = entry ? keyOf(entry) : ''
  remove.value = false
  deleting.value = ''
}
watch(
  () => desk.stashPath,
  () => {
    note.value = ''
    include.value = true
    work.value = undefined
    remove.value = false
    deleting.value = ''
  },
)
watch(
  [() => desk.lastRead, () => desk.stashPath],
  async ([, path], _, onCleanup) => {
    let live = true
    onCleanup(() => (live = false))
    problem.value = ''
    checking.value = false
    if (!path || !target.value) return
    checking.value = true
    try {
      const next = await rpc<Work>('working', desk.id, { path })
      if (!live) return
      work.value = next
      if (!site.value) problem.value = '分支已切换，请刷新后再操作。'
    } catch (e) {
      if (live) {
        problem.value = userError(e)
        work.value = undefined
      }
    } finally {
      if (live) checking.value = false
    }
  },
  { immediate: true },
)
watch(
  [() => desk.lastRead, () => desk.stashOid],
  async ([, requested], _, onCleanup) => {
    let live = true
    onCleanup(() => (live = false))
    issue.value = ''
    try {
      const next = await rpc<StashEntry[]>('stashes', desk.id)
      if (!live) return
      const old = records.value.find((x) => keyOf(x) === expanded.value)
      records.value = next
      if (requested) {
        expand(next.find((x) => x.oid === requested))
        desk.stashOid = ''
      } else if (loading.value && next.length) {
        expand(
          next.find((x) => x.automatic && x.branch === target.value?.tree?.branch) ||
            (next.length === 1 ? next[0] : undefined),
        )
      } else if (old && !next.some((x) => keyOf(x) === expanded.value)) {
        expand(next.find((x) => x.oid === old.oid))
      }
    } catch (e) {
      if (live) issue.value = userError(e)
    } finally {
      if (live) loading.value = false
    }
  },
  { immediate: true },
)
async function save() {
  if (!site.value || locked.value || !changes.value.length || blocked.value) return
  const id = desk.id
  const location = site.value
  const full = files.value.length === changes.value.length
  try {
    const entry = await write<StashEntry>('搁置改动', 'saveStash', {
      site: location,
      note: note.value.trim(),
      include: include.value,
    })
    note.value = ''
    include.value = true
    if (desk.id === id && full) shelveDraft(location, entry.oid)
    if (desk.id === id && desk.panel === 'stashes') desk.stashOid = entry.oid
    notify('已搁置 ' + entry.note, 'success')
  } catch (e) {
    fail(e)
  } finally {
    await refresh()
  }
}
function apply(entry: StashEntry) {
  if (!site.value || locked.value || blocked.value || tracked.value.length) return
  startRecovery({ restore: { site: site.value, oid: entry.oid, remove: remove.value } })
}
async function drop(entry: StashEntry) {
  if (locked.value || deleting.value !== keyOf(entry)) return
  deleting.value = ''
  try {
    await write('删除搁置', 'dropStash', { oid: entry.oid, slot: entry.slot })
    forgetShelvedDraft(entry.oid)
    expand()
    notify('已删除这条搁置，工作区文件未改变。', 'success')
  } catch (e) {
    fail(e)
  } finally {
    await refresh()
  }
}
</script>
<template>
  <div class="scroll stash-panel">
    <div class="form-page">
      <div class="page-heading row">
        <h1>搁置与恢复</h1>
        <span class="spacer"></span>
        <button class="icon-btn" :disabled="locked" title="刷新工作树和记录" @click="refresh()">
          <RefreshCw :class="{ spin: desk.refreshing }" />
        </button>
      </div>
      <section class="composer">
        <div class="row destination">
          <GitBranch />
          <select
            v-model="desk.stashPath"
            class="select"
            aria-label="操作工作树"
            data-id="stash-target"
            :title="target?.tree?.path"
            :disabled="!!desk.busy"
          >
            <option value="" disabled>选择工作树</option>
            <option v-for="e in validTrees" :key="e.key" :value="e.tree?.path">
              {{ e.name }}{{ e.tree?.main ? ' · 主工作树' : '' }}
            </option>
          </select>
          <span class="spacer"></span>
          <button class="text-btn quiet-btn" v-if="target" @click="choose(target, 'work')">
            查看更改<ArrowRight />
          </button>
        </div>
        <div class="notice error" v-if="problem || blocked">
          <TriangleAlert /><span>{{ problem || blocked }}</span>
        </div>
        <div v-else-if="!target" class="help">
          选择要保存或恢复改动的工作树。所有工作树共用一份搁置记录。
        </div>
        <div v-else-if="!work" class="help">读取工作树中…</div>
        <div class="clean row" v-else-if="!files.length" data-id="stash-clean">
          <CheckCircle2 />工作树干净<span v-if="records.length">，可以从下方恢复改动</span>
        </div>
        <form v-else @submit.prevent="save">
          <div class="summary row">
            <span>{{ files.length }} 个文件有改动</span>
            <span v-if="staged">已暂存 {{ staged }}</span>
            <span v-if="others">未跟踪 {{ others }}</span>
          </div>
          <input
            class="input"
            v-model="note"
            :disabled="!!desk.busy"
            data-id="stash-note"
            maxlength="160"
            placeholder="搁置说明（选填）"
            aria-label="搁置说明"
          />
          <div v-if="sensitive" class="help warn">可能敏感的文件也会写入本地 Git 对象库。</div>
          <div class="compose-controls row">
            <label v-if="others" class="row" title="不包含被 Git 忽略的文件"
              ><input
                type="checkbox"
                data-id="stash-include"
                v-model="include"
                :disabled="!!desk.busy"
              />包含未跟踪文件</label
            >
            <span v-else class="muted">保留暂存状态</span>
            <span class="spacer"></span>
            <button
              class="primary"
              type="submit"
              :disabled="locked || !changes.length"
              data-id="stash-save"
            >
              <LoaderCircle class="spin" v-if="desk.busy === '搁置改动'" /><Archive v-else />搁置
              {{ changes.length }} 个文件
            </button>
          </div>
        </form>
      </section>
      <div class="section-title row">
        <h3>仓库搁置</h3>
        <span class="muted" v-if="records.length">{{ records.length }}</span><span class="spacer"></span
        ><span class="muted">所有工作树共享</span>
      </div>
      <div v-if="loading" class="state-line"><LoaderCircle class="spin" />读取记录</div>
      <div v-else-if="issue" class="notice error">
        <TriangleAlert /><span>{{ issue }}</span>
      </div>
      <div v-else-if="!records.length" class="empty-list">
        <Archive />
        <strong>还没有搁置</strong>
        <p class="help">临时换任务时，先在这里收起改动。<br />拉取或合并时需要的搁置会自动处理。</p>
      </div>
      <section
        v-for="entry in records"
        :key="keyOf(entry)"
        class="record"
        :class="{ expanded: expanded === keyOf(entry) }"
      >
        <button
          class="record-title"
          data-id="stash-entry"
          :aria-expanded="expanded === keyOf(entry)"
          @click="expand(expanded === keyOf(entry) ? undefined : entry)"
        >
          <ChevronRight class="arrow" />
          <div class="record-body">
            <div class="row record-main">
              <span v-if="entry.automatic" class="automatic">自动</span
              ><strong class="truncate" :title="entry.note">{{ entry.note || '未命名的搁置' }}</strong>
            </div>
            <div class="row details">
              <GitBranch /><span class="truncate" :title="entry.branch">{{
                entry.branch || '未知分支'
              }}</span
              ><span>·</span><code :title="entry.oid">{{ oidShort(entry.oid) }}</code>
            </div>
          </div>
          <time :title="shortDate(entry.created, true)">{{ shortDate(entry.created) }}</time>
        </button>
        <template v-if="expanded === keyOf(entry)">
          <div v-if="entry.automatic && deleting !== keyOf(entry)" class="help leftover">
            这条自动搁置仍有备份。先检查工作树，避免重复恢复已经写回的改动。
          </div>
          <div
            v-if="deleting === keyOf(entry)"
            class="drop-row"
            @keydown.esc.stop.prevent="deleting = ''"
          >
            <p class="break">删除这条搁置后，将无法从列表找回。工作区文件不受影响。</p>
            <div class="row">
              <span class="spacer"></span>
              <button class="text-btn" @click="deleting = ''">取消</button>
              <button
                class="danger-btn"
                data-id="stash-confirm-drop"
                :disabled="locked"
                @click="drop(entry)"
              >
                确认删除
              </button>
            </div>
          </div>
          <div v-else class="record-controls">
            <div v-if="site && entry.branch && entry.branch !== site.branch" class="help warn break">
              来自 {{ entry.branch }}，恢复到 {{ site.branch }} 时将合并两边的改动。
            </div>
            <div class="row restore-row">
              <button
                data-id="stash-drop"
                class="icon-btn"
                title="删除这条搁置"
                aria-label="删除这条搁置"
                @click="deleting = keyOf(entry)"
                :disabled="locked"
              >
                <Trash2 />
              </button>
              <span class="spacer"></span>
              <template v-if="site && !blocked && !tracked.length">
                <label class="row"
                  ><input
                    type="checkbox"
                    data-id="stash-remove"
                    v-model="remove"
                    :disabled="locked"
                  />恢复后移除记录</label
                >
                <button
                  data-id="stash-apply"
                  class="primary apply"
                  :title="'恢复到 ' + site.branch"
                  @click="apply(entry)"
                  :disabled="locked"
                >
                  <ArchiveRestore /><span class="truncate">恢复到 {{ site.branch }}</span>
                </button>
              </template>
              <span v-else class="hint">{{
                !target
                  ? '请先选择工作树'
                  : blocked
                    ? '请先处理工作树状态'
                    : tracked.length
                      ? '请先搁置或提交当前改动，再恢复此记录。'
                      : '正在检查工作树'
              }}</span>
            </div>
          </div>
          <StashDetail :oid="entry.oid" />
        </template>
      </section>
    </div>
  </div>
</template>
<style scoped>
.stash-panel {
  flex: 1;
  scrollbar-gutter: stable;
}
.page-heading {
  margin-bottom: 15px;
}
.composer {
  background: var(--subtle);
  border: 1px solid var(--line);
  border-radius: 14px;
  padding: 13px 16px 14px;
}
.destination {
  gap: 7px;
  color: var(--muted);
}
.destination .select {
  width: auto;
  max-width: calc(100% - 118px);
  min-height: 30px;
  background: transparent;
  padding: 2px 3px;
  border-color: transparent;
  color: var(--text);
  font-size: 13.5px;
  font-weight: 580;
}
.destination .select:hover,
.destination .select:focus-visible {
  background: var(--canvas);
  border-color: var(--border);
}
select option {
  background: var(--canvas);
}
.clean,
.summary,
.compose-controls,
label,
.restore-row,
.section-title,
.details,
time,
.hint {
  font-size: 12px;
  color: var(--muted);
}
.clean {
  gap: 0;
  margin-top: 8px;
  flex-wrap: wrap;
}
.clean svg {
  color: var(--ok);
  margin-right: 7px;
  width: 15px;
}
.summary {
  margin: 8px 0 11px;
  gap: 0;
  flex-wrap: wrap;
}
.summary span + span::before {
  content: '·';
  padding: 0 8px;
}
.compose-controls {
  margin-top: 12px;
  flex-wrap: wrap;
  gap: 5px;
}
label {
  color: var(--label);
  cursor: pointer;
  gap: 6px;
}
.section-title {
  margin: 23px 0 10px;
  gap: 7px;
}
h3 {
  font-size: 13px;
  color: var(--text);
}
.empty-list {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  margin: 45px auto;
}
.empty-list svg {
  width: 28px;
  height: 28px;
  color: var(--faint);
  margin-bottom: 12px;
  stroke-width: 1.4;
}
.record {
  border-radius: 13px;
  border: 1px solid var(--line);
  margin-bottom: 9px;
  overflow: hidden;
}
.record.expanded {
  border-color: var(--border);
}
.record-title {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 9px;
  padding: 13px 15px 12px 11px;
  text-align: left;
  width: 100%;
}
.record-title:hover {
  background: var(--subtle);
}
.record-title .arrow {
  color: var(--muted);
  width: 15px;
}
.expanded .arrow {
  transform: rotate(90deg);
}
.record-body {
  flex: 1;
  min-width: 0;
}
.record-main {
  gap: 6px;
}
.record-main strong {
  font-size: 13.5px;
  font-weight: 570;
}
.automatic {
  border-radius: 5px;
  background: var(--active);
  color: var(--accent);
  padding: 1px 5px;
  font-size: 11px;
}
.details {
  margin-top: 4px;
  gap: 6px;
  font-size: 11.5px;
}
.details svg {
  width: 13px;
}
.details code {
  font-size: 11px;
}
time {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.record-controls,
.drop-row {
  padding: 0 14px 13px;
}
.leftover {
  margin: 0 14px 12px;
  padding: 8px 11px;
  color: var(--warning);
  background: var(--orange-bg);
  border-radius: 7px;
}
.record-controls .help {
  margin: 0 0 10px;
}
.restore-row {
  gap: 12px;
  flex-wrap: wrap;
}
.restore-row .icon-btn:hover {
  color: var(--bad);
  background: var(--bad-bg);
}
.apply {
  max-width: calc(100% - 185px);
  min-width: 112px;
}
.hint {
  flex: 0 1 auto;
  max-width: calc(100% - 45px);
  white-space: normal;
}
.drop-row p {
  margin-bottom: 7px;
  font-size: 12.5px;
  color: var(--bad);
}
@container inspector (max-width:480px) {
  .form-page {
    padding: 18px 13px;
  }
  .composer {
    padding: 9px 11px 12px;
  }
  .restore-row {
    gap: 7px;
  }
  .apply {
    max-width: calc(100% - 166px);
    padding: 6px 9px;
  }
  .record-controls {
    padding: 0 9px 11px;
  }
  .record-title {
    padding: 11px 9px;
    gap: 5px;
  }
  time {
    font-size: 11px;
  }
  .compose-controls .primary {
    padding: 6px 10px;
  }
}
</style>
