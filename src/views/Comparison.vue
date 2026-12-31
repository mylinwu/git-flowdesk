<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import {
  ArrowLeft,
  ArrowLeftRight,
  ArrowRight,
  ChevronDown,
  ChevronUp,
  Columns2,
  Rows2,
  LoaderCircle,
  GitMerge,
  FileDiff,
  FileX2,
  Search,
  TriangleAlert,
  GitCompare,
  ListFilter,
  X,
} from '@lucide/vue'
import { desk, setDiffMode } from '../lib/desk'
import { comparison, exitComparison, compareRefs, compareTarget } from '../lib/comparison'
import { startMerge } from '../lib/merge'
import { oidShort, total, userError } from '../lib/format'
import { rpc } from '../lib/api'
import type { Comparison, Patch } from '../lib/types'
import FileBadge from '../components/FileBadge.vue'
import ChangeList from '../components/ChangeList.vue'
import { layoutOf } from '../lib/fileTree'
import DiffCode from '../components/DiffCode.vue'
import BranchPicker from '../components/BranchPicker.vue'

const context = computed(() => comparison.value!)
const plan = computed(() => (context.value.kind === 'plan' ? context.value.plan : undefined))
const record = computed(() => (context.value.kind === 'history' ? context.value.record : undefined))
const branches = computed(() => context.value.kind === 'branches')
const conflicts = computed(() => new Set(plan.value?.sources.flatMap((s) => s.conflicts) || []))
const baseRef = ref(''),
  subjectRef = ref(''),
  fork = ref(true)
const base = computed(() => compareRefs.value.find((e) => e.ref === baseRef.value))
const subject = computed(() => compareRefs.value.find((e) => e.ref === subjectRef.value))
const target = computed(() => compareTarget(baseRef.value))
const loading = ref(false),
  err = ref('')
const range = shallowRef<Comparison>()
const selected = ref(''),
  filter = ref(''),
  filtering = ref(false),
  collapsed = ref(false)
const search = ref<HTMLInputElement>()
const filtered = computed(() => {
  const list = range.value?.files || []
  const term = filter.value.trim().toLowerCase()
  return term ? list.filter((f) => f.path.toLowerCase().includes(term)) : list
})
const layout = computed(() => layoutOf(filtered.value, desk.fileTree))
const files = computed(() => layout.value.files)
const truncated = computed(() => !!range.value && range.value.fileCount > range.value.files.length)
const stats = computed(() => total(range.value?.files || []))
const index = computed(() => files.value.findIndex((f) => f.path === selected.value))
const current = computed(() => files.value[index.value])
const split = computed(() => desk.split && !['A', 'D'].includes(current.value?.status || ''))
const change = shallowRef<Patch>()
const reading = ref(false),
  problem = ref('')
const title = computed(() => (branches.value ? '比较分支' : plan.value ? '合并预览' : '操作前后'))
const back = computed(
  () =>
    ({
      merge: '返回合并',
      records: '返回操作记录',
      trees: '返回工作树',
      settings: '返回设置',
      inspect: '返回详情',
      compare: '返回详情',
      stashes: '返回搁置',
    })[context.value.back],
)

watch(
  context,
  (c) => {
    baseRef.value = c.kind === 'branches' ? c.base : ''
    subjectRef.value = c.kind === 'branches' ? c.subject : ''
    fork.value = true
    collapsed.value = false
    filtering.value = false
  },
  { immediate: true },
)
watch(
  [context, () => base.value?.oid, () => subject.value?.oid, baseRef, subjectRef, fork],
  async (_, __, cancel) => {
    let active = true
    cancel(() => (active = false))
    const ctx = context.value
    err.value = ''
    filter.value = ''
    selected.value = ''
    range.value = undefined
    loading.value = false
    if (ctx.kind === 'plan') {
      const p = ctx.plan
      range.value = {
        before: p.targetOid,
        after: p.previewOid,
        files: p.files,
        fileCount: p.fileCount,
        ahead: 0,
        behind: 0,
      }
      selected.value = (p.files.find((f) => f.path === ctx.file) || files.value[0])?.path || ''
      return
    }
    const before = ctx.kind === 'branches' ? base.value?.oid : ctx.record.from
    const after = ctx.kind === 'branches' ? subject.value?.oid : ctx.record.to
    if (!before || !after) return
    loading.value = true
    try {
      const value = await rpc<Comparison>('compare', desk.id, {
        base: before,
        subject: after,
        fork: ctx.kind === 'branches' && fork.value,
      })
      if (!active) return
      range.value = value
      selected.value = files.value[0]?.path || ''
    } catch (e) {
      if (active) err.value = userError(e)
    } finally {
      if (active) loading.value = false
    }
  },
  { immediate: true },
)
watch(files, (list) => {
  if (!list.some((f) => f.path === selected.value)) selected.value = list[0]?.path || ''
})
watch(
  [range, selected],
  async (_, __, cancel) => {
    let active = true
    cancel(() => (active = false))
    reading.value = false
    problem.value = ''
    change.value = undefined
    const pair = range.value
    if (!pair || !current.value || current.value.binary) return
    reading.value = true
    try {
      const patch = await rpc<Patch>('rangePatch', desk.id, {
        before: pair.before,
        after: pair.after,
        file: selected.value,
      })
      if (active) change.value = patch
    } catch (e) {
      if (active) problem.value = userError(e)
    } finally {
      if (active) reading.value = false
    }
  },
  { immediate: true },
)
function flip() {
  const prior = baseRef.value
  baseRef.value = subjectRef.value
  subjectRef.value = prior
}
function find() {
  filtering.value = !filtering.value
  if (filtering.value) {
    collapsed.value = false
    nextTick(() => search.value?.focus())
  } else filter.value = ''
}
function step(by: number) {
  const next = files.value[index.value + by]
  if (next) selected.value = next.path
}
defineExpose({ step })
</script>

<template>
  <div class="inspector scroll compare" data-id="comparison">
    <div class="inspection-content">
      <div class="row heading">
        <button
          class="text-btn return-btn"
          data-id="compare-back"
          @click="exitComparison"
          :title="back + '  Esc'"
        >
          <ArrowLeft />{{ back }}
        </button>
        <span class="spacer"></span>
        <div v-if="branches" class="segments views">
          <button data-id="compare-fork" :class="{ on: fork }" @click="fork = true">分叉后改动</button>
          <button data-id="compare-tips" :class="{ on: !fork }" @click="fork = false">两端快照</button>
        </div>
        <span v-else class="muted">{{ title }} · 只读</span>
      </div>
      <template v-if="branches">
        <div class="pair">
          <BranchPicker title="基准" :entries="compareRefs" :exclude="subjectRef" v-model="baseRef" />
          <button
            class="icon-btn"
            title="交换比较方向"
            data-id="compare-flip"
            :disabled="!subject || !base"
            @click="flip"
          >
            <ArrowLeftRight />
          </button>
          <BranchPicker title="查看" :entries="compareRefs" :exclude="baseRef" v-model="subjectRef" />
        </div>
        <div class="row scope">
          <div>
            <div v-if="range" class="delta">
              <b>所选分支</b> 独有 {{ range.ahead }} 个提交<span>·</span><b>基准</b> 独有
              {{ range.behind }} 个提交
            </div>
            <span class="muted">{{
              fork
                ? '仅显示所选分支自共同祖先以来的改动。'
                : '直接比较两个版本的文件内容，包含两边各自的改动。'
            }}</span>
          </div>
          <span class="spacer"></span>
          <button
            v-if="target && subject && range?.ahead"
            class="secondary"
            data-id="compare-merge"
            :title="'预检 ' + subject.name + ' → ' + target.name"
            @click="startMerge(subject, 'merge', target.name)"
          >
            <GitMerge /><span class="truncate">预检合入 {{ target.name }}</span>
          </button>
        </div>
      </template>
      <template v-else-if="plan">
        <div class="summary">
          <h1 class="break">
            {{ plan.sources.map((s) => s.name).join(' + ') }} → {{ plan.request.target }}
          </h1>
        </div>
        <div v-if="conflicts.size" class="notice caution">
          <TriangleAlert /><span
            >仅预演到首个冲突步骤。标记反映冲突现场，AI 尚未处理。{{
              plan.sources.some((s) => s.pending) ? '后续来源暂未计入。' : ''
            }}</span
          >
        </div>
        <p v-else class="muted">对比目标分支当前版本与 Git 预演结果。仅包含已提交的改动。</p>
      </template>
      <template v-else-if="record">
        <div class="summary">
          <h1>
            {{ record.action }} <small class="muted">{{ record.time }}</small>
          </h1>
        </div>
        <p class="break muted">{{ record.detail }}</p>
        <div class="row hashes">
          <code>{{ oidShort(record.from) }}</code><ArrowRight /><code>{{ oidShort(record.to) }}</code>
        </div>
      </template>

      <div v-if="err" class="notice error">
        <TriangleAlert /><span>{{ err }}</span>
      </div>
      <div v-else-if="loading" class="state-line"><LoaderCircle class="spin" />正在比较版本</div>
      <div v-else-if="!range" class="empty compact-empty"><GitCompare />选择两个分支查看差异</div>
      <div v-else-if="!range.fileCount" class="empty compact-empty">
        <FileDiff />这个范围内没有文件差异
      </div>
      <template v-else>
        <div class="diff-toolbar row">
          <button
            class="toggle-files"
            @click="collapsed = !collapsed"
            :aria-expanded="!collapsed"
            title="收起或展开文件列表"
          >
            <ChevronDown v-if="!collapsed" /><ChevronUp v-else /><b>{{ range.fileCount }} 个文件</b>
          </button>
          <template v-if="!truncated"
            ><span class="added">+{{ stats.plus }}</span
            ><span class="removed">−{{ stats.minus }}</span></template
          >
          <span class="spacer"></span>
          <div class="segments views">
            <button :class="{ on: desk.split }" title="左右对照" @click="setDiffMode(true)">
              <Columns2 /><span>左右对照</span>
            </button>
            <button :class="{ on: !desk.split }" title="统一视图" @click="setDiffMode(false)">
              <Rows2 /><span>统一视图</span>
            </button>
          </div>
        </div>
        <div v-if="truncated" class="help">
          仅列出前 {{ range.files.length }} 个文件，实际共 {{ range.fileCount }} 个。
        </div>
        <div v-if="!collapsed" class="file-box">
          <ChangeList
            :comparison="layout"
            :current-path="selected"
            :conflicts="conflicts"
            :filter="filter"
            :scope="'compare:' + desk.id + ':' + range.before + ':' + range.after"
            @open="selected = $event"
          >
            <template #heading>
              <label class="search" v-if="filtering"
                ><Search /><input
                  v-model="filter"
                  ref="search"
                  placeholder="筛选变更路径"
                  @keydown.esc.prevent.stop="find"
                />
                <button class="icon-btn sm" title="清除筛选" @click.prevent="find"><X /></button>
              </label>
              <button v-else class="filter-link text-btn" data-id="compare-filter" @click="find">
                <ListFilter />筛选文件
              </button>
              <span class="muted" v-if="filter">{{ files.length }} / {{ range.files.length }}</span>
            </template>
          </ChangeList>
        </div>
        <article v-if="current" class="change-card">
          <div class="diff-head row">
            <FileBadge :path="current.path" />
            <b class="truncate selectable" :title="current.path">{{ current.path }}</b>
            <div class="spacer"></div>
            <div class="pager row" v-if="files.length > 1">
              {{ index + 1 }} / {{ files.length }}
              <button
                class="icon-btn sm"
                title="上一个文件  Alt+↑"
                :disabled="index <= 0"
                @click="step(-1)"
              >
                <ChevronUp />
              </button>
              <button
                class="icon-btn sm"
                title="下一个文件  Alt+↓"
                :disabled="index >= files.length - 1"
                @click="step(1)"
              >
                <ChevronDown />
              </button>
            </div>
          </div>
          <div class="diff-captions" v-if="split && !current.binary">
            <span
              >{{ plan ? '合并前' : record ? '操作前' : fork ? '共同祖先' : '基准' }}
              <code>{{ oidShort(range.before) }}</code></span
            >
            <span
              >{{ plan ? (conflicts.size ? '冲突现场' : '预演结果') : record ? '操作后' : '所选分支' }}
              <code v-if="!plan">{{ oidShort(range.after) }}</code></span
            >
          </div>
          <div class="notice error" v-if="problem">
            <TriangleAlert /><span>{{ problem }}</span>
          </div>
          <div class="state-line diff-loader" v-else-if="reading">
            <LoaderCircle class="spin" />读取差异
          </div>
          <div class="state-line diff-loader" v-else-if="current.binary || change?.binary">
            <FileX2 />二进制文件，无文本差异
          </div>
          <div class="state-line diff-loader" v-else-if="change?.truncated">文件过大，已跳过渲染</div>
          <DiffCode v-else-if="change?.content" :content="change.content" :split="split" />
          <div class="state-line diff-loader" v-else>没有文本差异</div>
        </article>
      </template>
    </div>
  </div>
</template>
<style scoped>
.compare .inspection-content {
  padding-top: 18px;
}
.heading {
  gap: 8px;
  margin-bottom: 18px;
}
.return-btn {
  margin-left: -7px;
  color: var(--muted);
}
.hashes {
  gap: 8px;
  font-size: 12px;
}
.summary h1 {
  font-size: 18px;
}
.summary small {
  font-size: 12px;
  font-weight: 420;
  margin-left: 8px;
}
.pair {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 30px minmax(0, 1fr);
  gap: 10px;
  align-items: center;
}
.scope {
  margin-top: 11px;
  gap: 6px;
  font-size: 12px;
  line-height: 1.7;
}
.scope .secondary {
  max-width: 40%;
  height: 32px;
  font-size: 12px;
  padding: 0 10px;
}
.delta span {
  padding: 0 8px;
  color: var(--muted);
}
.delta b {
  font-weight: 540;
}
.diff-toolbar {
  margin: 18px 0 9px;
}
.toggle-files {
  gap: 4px;
}
.toggle-files svg {
  width: 14px;
  color: var(--muted);
}
.file-box {
  margin-bottom: 15px;
  border: 1px solid var(--line);
  border-radius: 11px;
  padding: 5px;
}
.file-box .search {
  height: 30px;
  min-width: 0;
  flex: 1;
}
.file-box .search input {
  min-width: 0;
}
.file-box .filter-link {
  font-size: 12px;
  color: var(--muted);
  gap: 6px;
}
.file-box .filter-link:hover {
  color: var(--text);
}
button[aria-pressed='true'] {
  background: var(--lavender);
  color: var(--accent);
}
@container inspector (max-width:560px) {
  .pair {
    gap: 4px;
  }
  .diff-toolbar .views button span {
    display: none;
  }
  .diff-toolbar .views button svg {
    display: block;
  }
  .scope {
    flex-wrap: wrap;
  }
  .scope .secondary {
    max-width: 100%;
  }
  .diff-toolbar {
    gap: 5px;
  }
}
</style>
