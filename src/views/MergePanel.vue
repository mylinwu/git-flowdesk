<script setup lang="ts">
import { computed, ref, watch, nextTick, onMounted, onUnmounted } from 'vue'
import {
  ArrowRight,
  ArrowDownUp,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  ChevronsUpDown,
  Cloud,
  ExternalLink,
  GitBranch,
  FileDiff,
  GitMerge,
  GitPullRequestArrow,
  LoaderCircle,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Square,
  TriangleAlert,
  X,
  FolderCheck,
  Archive,
} from '@lucide/vue'
import {
  desk,
  currentAgent,
  currentModel,
  locals,
  foreign,
  branchFor,
  stashes,
  choose,
  trees,
  prefs,
  remotes,
  settings,
  stop,
  sync,
  copy,
  fetchNow,
  launch,
  panel,
} from '../lib/desk'
import { protectedName, pretty, local, oidShort, shortDate } from '../lib/format'
import {
  flow,
  running,
  editing,
  modes,
  canStart,
  needsRemote,
  chooseUntrackedRemote,
  lastStep,
  route,
  followup,
  updateMode,
  updateTarget,
  toggleSource,
  moveSource,
  reverse,
  schedule,
  executeMerge,
  viewResult,
  viewPending,
  closeFlow,
  startMerge,
  currentPolicy,
} from '../lib/merge'
import { comparePlan } from '../lib/comparison'
import FileBadge from '../components/FileBadge.vue'
import ShelveNotice from '../components/ShelveNotice.vue'
import DiffCode from '../components/DiffCode.vue'
const q = ref('')
const picker = ref<HTMLInputElement>()
const scroll = ref<HTMLElement>()
const started = ref(Date.now())
let timer: number
onMounted(() => {
  timer = window.setInterval(() => (started.value = Date.now()), 1000)
})
onUnmounted(() => clearInterval(timer))
const elapsed = computed(() =>
  Math.max(0, Math.floor(((flow.finish || started.value) - flow.start) / 1000)),
)
const req = computed(() => flow.request),
  plan = computed(() => flow.plan),
  out = computed(() => flow.outcome)
const source = computed(() => flow.opened === 'source')
const flags = computed(() => plan.value?.sources.flatMap((s) => s.conflicts) ?? [])
const recovering = computed(() => !!(flow.restore || flow.pull || out.value?.needsRecovery))
const targetTree = computed(() => trees.value.find((e) => e.tree?.branch === req.value.target))
function seeChanges() {
  if (targetTree.value) choose(targetTree.value, 'work')
  else viewPending()
}
const title = computed(() =>
  recovering.value
    ? running.value
      ? flow.pull && !flow.restore
        ? '正在拉取并恢复'
        : '正在恢复搁置'
      : flow.state === 'review'
        ? '确认恢复冲突'
        : flow.state === 'error'
          ? flow.restore
            ? '恢复已停止'
            : '拉取未完成'
          : flow.state === 'partial'
            ? '本地改动待处理'
            : flow.pull
              ? '拉取与恢复完成'
              : '本地改动已恢复'
    : flow.pending && flow.state === 'complete'
      ? '冲突已解决'
      : flow.pending && running.value
        ? '接续已有合并'
        : {
            idle: '新建合并请求',
            draft: '新建合并请求',
            planning: '新建合并请求',
            ready: '新建合并请求',
            running: '正在合并',
            review: '需要确认的冲突',
            error: '合并已停止',
            partial: '部分操作已完成',
            complete: req.value.mode === 'pr' ? '已发起审核' : '合并完成',
          }[flow.state],
)
const options = computed(() => {
  const entries = source.value ? [...locals.value, ...foreign.value] : locals.value
  return entries.filter(
    (e) =>
      (source.value
        ? e.ref !== local(req.value.target)
        : !protectedName(e.name) && !req.value.sources.includes(e.ref)) &&
      e.name.toLowerCase().includes(q.value.trim().toLowerCase()),
  )
})
const count = computed(() => plan.value?.sources.reduce((n, s) => n + s.count, 0) || 0)
const canReverse = computed(
  () =>
    req.value.sources.length === 1 &&
    req.value.sources[0].startsWith('refs/heads/') &&
    !protectedName(pretty(req.value.sources[0])) &&
    !!req.value.target,
)
const action = computed(() =>
  req.value.mode === 'pr' ? '推送并发起 PR' : req.value.mode === 'push' ? '合并并推送' : '确认本地合并',
)
const policy = computed(() => currentPolicy())
const modeInfo = computed(() => modes.find((m) => m.id === req.value.mode))
const bad = computed(() => !!plan.value?.blocked.length)
const candidates = computed(() => out.value?.answers || [])
const issueCount = computed(() => candidates.value.filter((a) => a.result.unsure).length)
const needsFetch = computed(
  () => plan.value?.remote && plan.value.blocked.some((s) => s.includes('Fetch')),
)
const hints = computed(() => {
  if (flow.error) return '查看停止原因'
  if (!plan.value) return ''
  if (bad.value) return plan.value.blocked.length + ' 项待处理'
  return [
    count.value + ' 个提交',
    plan.value.shelf ? '自动搁置 ' + plan.value.shelf.count + ' 项' : '',
    flags.value.length ? flags.value.length + ' 个冲突文件' : '',
    plan.value.warnings.length ? plan.value.warnings.length + ' 项提醒' : '',
  ]
    .filter(Boolean)
    .join(' · ')
})
function showChecks() {
  const el = scroll.value?.querySelector('.notice.error, .notice.caution, .preflight')
  el?.scrollIntoView({ block: 'start', behavior: 'smooth' })
}
async function fetchAndCheck() {
  if (!plan.value || desk.busy) return
  const request = req.value
  await fetchNow(plan.value.remote)
  if (req.value === request && editing.value) schedule(true)
}
function pick(ref: string, name: string) {
  if (source.value) toggleSource(ref)
  else updateTarget(name)
}
function toggle(p: string) {
  flow.opened = flow.opened === p ? '' : p
}
function selectFirst() {
  const e = options.value[0]
  if (e) pick(e.ref, e.name)
}
watch(
  () => flow.opened,
  async () => {
    q.value = ''
    await nextTick()
    picker.value?.focus({ preventScroll: true })
    picker.value?.closest('.merge-options')?.scrollIntoView({ block: 'nearest' })
  },
  { immediate: true },
)
watch(
  () => flow.state,
  async (state, old) => {
    if (!['running', 'complete', 'partial', 'review', 'error'].includes(state) && old !== 'complete')
      return
    await nextTick()
    scroll.value?.scrollTo(0, 0)
  },
)
function trackTarget() {
  const target = branchFor(req.value.target)
  if (target) sync('pull', target)
}
function retryPush() {
  const target = branchFor(req.value.target)
  if (target) sync('push', target)
}
</script>
<template>
  <div class="merge-pane">
    <div class="scroll merge-scroll" ref="scroll">
      <div class="form-page">
        <div class="row page-heading">
          <h1>{{ title }}</h1>
          <div class="spacer"></div>
          <button
            v-if="editing || flow.state === 'review'"
            class="text-btn quiet-btn"
            @click="closeFlow"
          >
            {{
              flow.state === 'review' ? (flow.restore ? '保留搁置，稍后处理' : '放弃本次结果') : '取消'
            }}
          </button>
          <button class="text-btn quiet-btn" v-else-if="!running && !recovering" @click="startMerge()">
            <Plus />新建合并
          </button>
        </div>
        <template v-if="(flow.pending || recovering) && flow.state === 'error'">
          <p class="route-line break">{{ route }}</p>
          <div class="notice error">
            <TriangleAlert /><span>{{ flow.error }}</span>
          </div>
        </template>
        <template v-else-if="editing">
          <p class="lead">在独立工作树完成合并。当前目录不会切换分支。</p>
          <div class="merge-picker">
            <div class="form-label row"><b>来源分支</b><span class="muted">按所选顺序合入</span></div>
            <div class="select-box" :class="{ open: source }">
              <div class="source-item row" v-for="(s, i) in req.sources" :key="s">
                <Cloud v-if="s.startsWith('refs/remotes/')" /><GitBranch v-else />
                <b class="truncate" :title="s">{{ pretty(s) }}</b>
                <span class="muted" v-if="plan?.sources[i]">{{ plan.sources[i].count }} 个提交</span>
                <span class="spacer"></span>
                <template v-if="req.sources.length > 1"
                  ><button
                    :disabled="!i"
                    class="icon-btn sm"
                    title="提前合并"
                    @click="moveSource(i, -1)"
                  >
                    <ChevronUp /></button
                  ><button
                    :disabled="i === req.sources.length - 1"
                    class="icon-btn sm"
                    title="稍后合并"
                    @click="moveSource(i, 1)"
                  >
                    <ChevronDown /></button
                ></template>
                <button class="icon-btn sm" :title="'移除 ' + pretty(s)" @click="toggleSource(s)">
                  <X />
                </button>
              </div>
              <button data-id="source" class="add-source" @click="toggle('source')">
                <Plus />{{ req.sources.length ? '添加来源' : '选择来源分支' }}
              </button>
            </div>
            <button v-if="canReverse" class="swap-btn" title="交换来源和目标" @click="reverse">
              <ArrowDownUp />
            </button>
            <div class="form-label row"><b>目标分支</b><span class="muted">本地分支</span></div>
            <button
              class="select-box target-row row"
              :class="{ open: flow.opened === 'target' }"
              data-id="target"
              @click="toggle('target')"
            >
              <GitMerge /><b class="truncate">{{ req.target || '选择目标分支' }}</b
              ><span class="spacer"></span
              ><code class="muted" v-if="plan">{{ oidShort(plan.targetOid) }}</code
              ><ChevronsUpDown />
            </button>
            <div
              class="popup merge-options"
              :class="source ? 'source-options' : 'target-options'"
              v-if="flow.opened"
            >
              <div class="search">
                <Search /><input
                  v-model="q"
                  ref="picker"
                  :placeholder="source ? '查找本地或远程分支' : '查找可写入的本地分支'"
                  @keydown.enter="selectFirst"
                />
              </div>
              <div class="scroll">
                <button
                  v-for="e in options"
                  :key="e.key"
                  :data-option="e.ref"
                  @click="pick(e.ref, e.name)"
                >
                  <Cloud v-if="e.type === 'remote'" /><GitBranch v-else /><b class="truncate">{{
                    e.name
                  }}</b
                  ><span class="spacer"></span
                  ><Check v-if="source ? req.sources.includes(e.ref) : req.target === e.name" /><span
                    v-else-if="e.tree?.count"
                    class="muted"
                    >{{ e.tree.count }} 个更改</span
                  ><code>{{ oidShort(e.oid) }}</code>
                </button>
                <div class="state-line" v-if="!options.length">暂无可选分支</div>
              </div>
            </div>
          </div>
          <div class="form-label"><b>完成方式</b></div>
          <div class="segments merge-modes">
            <button
              v-for="m in modes"
              :key="m.id"
              :data-mode="m.id"
              :class="{ on: req.mode === m.id }"
              @click="updateMode(m.id)"
            >
              {{ m.title }}
            </button>
          </div>
          <p class="help">{{ modeInfo?.note }}</p>
          <label class="form-label" v-if="needsRemote">
            <b>目标分支尚未跟踪上游</b>
            <select
              class="select"
              data-id="merge-remote"
              :disabled="!!desk.busy"
              :value="req.untrackedRemote || ''"
              @change="chooseUntrackedRemote(($event.target as HTMLSelectElement).value)"
            >
              <option value="" disabled>选择本次使用的远程仓库</option>
              <option v-for="remote in remotes" :key="remote" :value="remote">
                {{ remote }} · {{ desk.snap?.remotes[remote] }}
              </option>
            </select>
          </label>
          <div v-if="flow.state === 'planning'" class="loading-box row">
            <LoaderCircle class="spin" />正在预检分支版本、待合入提交与冲突…
          </div>
          <div v-if="flow.error" class="notice error">
            <TriangleAlert /><span>{{ flow.error }}</span>
          </div>
          <template v-if="plan">
            <div v-if="req.mode !== 'local' && plan.url" class="notice">
              <Cloud />
              <div class="break">
                <b>{{ plan.remote }}/{{ plan.dest }}</b
                ><br />{{ plan.url }}
              </div>
            </div>
            <ShelveNotice v-if="plan.shelf && !bad" :preview="plan.shelf" />
            <div v-for="w of plan.blocked" :key="w" class="notice error">
              <TriangleAlert /><span>{{ w }}</span>
            </div>
            <div v-for="w of plan.warnings" :key="w" class="notice caution" :title="w">
              <TriangleAlert /><span class="break">{{
                w.startsWith('将快进已检出的目标目录，不切换分支。\n')
                  ? '将同步已检出的「' + req.target + '」工作树，当前目录不会切换分支。'
                  : w
              }}</span>
            </div>
            <div class="preflight" :class="{ caution: flags.length }">
              <div class="row">
                <Sparkles v-if="flags.length" /><ShieldCheck v-else />
                <b>{{
                  flags.length
                    ? '预检发现 ' + flags.length + ' 个冲突文件'
                    : bad
                      ? '预检有待处理项'
                      : '预检通过，未发现冲突'
                }}</b>
                <span class="spacer"></span
                ><button class="icon-btn sm" title="重新预检" @click="schedule(true)">
                  <RefreshCw />
                </button>
              </div>
              <p v-if="flags.length && !prefs?.aiDisabled">
                将由 {{ currentAgent?.name }} 批量处理全部文本冲突。无法判断的结果会暂停。
              </p>
              <div class="tags" v-if="flags.length">
                <button
                  v-for="f in flags"
                  :key="f"
                  :title="'查看冲突现场 ' + f"
                  @click="comparePlan(plan, f)"
                >
                  <code>{{ f }}</code>
                </button>
              </div>
              <button
                v-if="plan.fileCount"
                data-id="preview-diff"
                class="preview-diff row"
                @click="comparePlan(plan)"
              >
                <FileDiff />{{ flags.length ? '查看冲突现场' : '查看合并后的改动' }}
                <span class="spacer"></span> <span>{{ plan.fileCount }} 个文件</span><ChevronRight />
              </button>
              <details v-if="count" class="plan-details">
                <summary><ChevronRight />{{ count }} 个待合入提交</summary>
                <div v-for="s in plan.sources" :key="s.reference">
                  <h4>{{ s.name }} <span class="muted" v-if="s.pending">· 上一步完成后复检</span></h4>
                  <div class="mini-commit row" v-for="c in s.commits" :key="c.oid">
                    <code>{{ oidShort(c.oid) }}</code><span class="truncate" :title="c.subject">{{
                      c.subject
                    }}</span
                    ><span class="spacer"></span><small>{{ c.author }} · {{ shortDate(c.ts) }}</small>
                  </div>
                  <p class="help" v-if="s.count > s.commits.length">显示前 {{ s.commits.length }} 条</p>
                </div>
              </details>
            </div>
          </template>
          <button class="agent-summary row" @click="settings('agent')">
            <Sparkles /><span
              >{{ policy
              }}<small v-if="!prefs?.aiDisabled"
                >{{ currentAgent?.name }} · {{ currentModel }}</small
              ></span
            ><span class="spacer"></span><ChevronRight />
          </button>
          <p class="help" v-if="flags.length && !prefs?.aiDisabled">
            冲突片段和必要上下文会交给本机 CLI，可能传送到其模型服务。
          </p>
        </template>
        <template v-else>
          <p class="route-line break">{{ route }}</p>
          <div class="running-block" v-if="running">
            <div class="row">
              <LoaderCircle class="spin" /><strong>{{ lastStep?.message || '正在准备' }}</strong
              ><span class="spacer"></span><code>{{ lastStep?.percent || 0 }}%</code>
            </div>
            <div class="progress"><div :style="{ width: (lastStep?.percent || 2) + '%' }"></div></div>
            <div class="row help">
              <span v-if="flags.length || flow.pending || lastStep?.phase === 'ai'"
                >{{ currentAgent?.name }} · {{ currentModel }}</span
              ><span v-else>{{ recovering ? '恢复本地改动' : modeInfo?.title }}</span
              ><span class="spacer"></span>{{ elapsed }} 秒
            </div>
            <div class="in-flight" v-if="flags.length">
              <div class="row" v-for="file in flags" :key="file">
                <FileBadge :path="file" /><span class="truncate" :title="file">{{ file }}</span
                ><span class="spacer"></span>
                <small
                  class="ok"
                  v-if="
                    flow.steps.some((s) => s.phase === 'resolved' && s.message === '已处理 ' + file)
                  "
                  ><Check /> 已处理</small
                >
                <small class="ai-active" v-else-if="lastStep?.phase === 'ai'"
                  ><Sparkles /> AI 处理中</small
                ><small v-else>等待处理</small>
              </div>
            </div>
          </div>
          <div
            v-if="out && !running"
            class="result-card"
            :class="{ success: out.state === 'complete' }"
          >
            <div class="row">
              <CheckCircle2 v-if="out.state === 'complete'" /><TriangleAlert v-else /><strong>{{
                out.message
              }}</strong>
            </div>
            <div v-if="out.head" class="row result-meta">
              <button class="hash" @click="copy(out.head)">{{ oidShort(out.head) }} · 复制</button
              ><span v-if="candidates.length">处理 {{ candidates.length }} 处冲突</span
              ><span>用时 {{ elapsed }} 秒</span>
            </div>
            <p v-if="out.bridge" class="help break">远程集成分支 {{ out.bridge }}</p>
          </div>
          <div class="step-log" v-if="flow.steps.length">
            <h3>执行过程</h3>
            <div v-for="(step, i) in flow.steps" :key="i" class="row log-step">
              <LoaderCircle v-if="running && i === flow.steps.length - 1" class="spin" /><Sparkles
                v-else-if="step.phase === 'ai' || step.phase === 'resolved'"
              /><Check v-else /> <span class="break">{{ step.message }}</span><span
                class="spacer"
              ></span
              ><time>{{ step.time }}</time>
            </div>
          </div>
          <template v-if="out && !running && candidates.length">
            <div class="row section-title">
              <h3>AI 处理结果</h3>
              <span class="muted">{{ candidates.length }} 处 · {{ issueCount }} 处待判断</span>
            </div>
            <details
              v-for="(a, i) in candidates"
              :key="a.result.id"
              class="answer"
              :open="flow.state === 'review' && (i === 0 || a.result.unsure)"
            >
              <summary class="row">
                <ChevronRight /><FileBadge :path="a.conflict.path" /><b class="truncate">{{
                  a.conflict.path
                }}</b
                ><span class="muted" v-if="a.layer">{{ a.layer }}</span
                ><span class="muted">#{{ i + 1 }}</span
                ><span class="spacer"></span
                ><small class="warn" v-if="a.result.unsure">意图待确认</small>
              </summary>
              <div class="answer-inner">
                <p>{{ a.result.why }}</p>
                <details class="side-code">
                  <summary>查看两边的冲突块</summary>
                  <p>{{ a.layer ? '当前版本' : '目标分支' }}</p>
                  <pre class="selectable">{{ a.conflict.target }}</pre>
                  <p>{{ a.layer ? '搁置的本地改动' : '来源分支' }}</p>
                  <pre class="selectable">{{ a.conflict.source }}</pre>
                </details>
                <template v-if="flow.state === 'review'"
                  ><label class="form-label">将要写入的内容</label
                  ><textarea
                    class="input code-input"
                    spellcheck="false"
                    rows="6"
                    v-model="a.result.code"
                  ></textarea>
                </template>
                <template v-else
                  ><p>{{ a.layer ? '恢复后的变化' : '相对目标分支的变化' }}</p>
                  <DiffCode
                    content=""
                    :from="a.conflict.target"
                    :to="a.result.code"
                    :path="a.conflict.path"
                    :split="false"
                /></template>
              </div>
            </details>
          </template>
        </template>
      </div>
    </div>
    <div class="action-bar">
      <template v-if="recovering && !running && flow.state !== 'review'">
        <button
          class="secondary"
          data-id="review-stashes"
          @click="stashes(targetTree, flow.restore?.oid || out?.restore?.oid || out?.backupOid)"
        >
          <Archive />搁置记录
        </button>
        <span class="spacer"></span>
        <button class="primary" data-id="show-restored" @click="seeChanges">
          查看本地更改<ArrowRight />
        </button>
      </template>
      <template v-else-if="flow.pending && !running && flow.state !== 'review'">
        <button class="primary" @click="viewPending">
          {{ flow.state === 'complete' ? '去完成合并提交' : '返回工作树' }}<ArrowRight />
        </button>
      </template>
      <template v-else-if="editing">
        <button
          v-if="hints"
          class="preflight-jump truncate"
          :class="{ warn: bad || flags.length || flow.error || plan?.warnings.length }"
          :title="hints + '，定位到预检结果'"
          data-id="show-checks"
          @click="showChecks"
        >
          <TriangleAlert
            v-if="bad || flags.length || flow.error || plan?.warnings.length"
          /><ShieldCheck v-else />
          <span class="truncate">{{ hints }}</span>
        </button>
        <span v-else class="muted truncate">{{
          flow.state === 'planning'
            ? '预检中'
            : !req.sources.length
              ? '请选择来源'
              : !req.target
                ? '请选择目标'
                : bad
                  ? '请先处理预检提示'
                  : flow.error
                    ? '操作未执行完成'
                    : count + ' 个提交'
        }}</span>
        <div class="spacer"></div>
        <button class="secondary" v-if="flow.error" :disabled="!!desk.busy" @click="schedule(true)">
          <RefreshCw />重新预检
        </button>
        <button v-if="needsFetch" class="secondary" :disabled="!!desk.busy" @click="fetchAndCheck">
          Fetch 并复检
        </button>
        <button
          class="secondary"
          v-else-if="
            plan?.blocked.some((s) => s.includes('落后远程') || s.includes('目标本地分支')) &&
            req.target
          "
          @click="trackTarget"
        >
          拉取目标
        </button>
        <button
          v-if="!flow.error"
          class="primary"
          data-id="execute-merge"
          :disabled="!canStart || !!flow.opened"
          @click="executeMerge"
        >
          <LoaderCircle class="spin" v-if="flow.state === 'planning'" /><GitPullRequestArrow
            v-else-if="req.mode === 'pr'"
          /><Sparkles v-else-if="flags.length" /><GitMerge v-else />
          {{
            flags.length && prefs?.aiDisabled
              ? '需先处理冲突'
              : flags.length && req.mode === 'local'
                ? 'AI 批量解决并合并'
                : action
          }}
        </button>
      </template>
      <template v-else-if="running">
        <button
          class="text-btn"
          :disabled="!desk.cancelable || desk.stopping"
          data-id="stop"
          @click="stop"
        >
          <Square />{{
            desk.stopping
              ? '停止中'
              : desk.cancelable
                ? flow.restore
                  ? '停止恢复'
                  : '停止合并'
                : flow.pull
                  ? '拉取与恢复中'
                  : '正在写入'
          }}
        </button>
        <div class="spacer"></div>
        <button class="secondary" @click="panel('inspect')">后台继续<ArrowRight /></button>
      </template>
      <template v-else-if="out">
        <button
          v-if="flow.state === 'review'"
          data-id="approve-batch"
          class="primary"
          :disabled="!!desk.busy"
          @click="executeMerge"
        >
          <Check />{{ flow.restore ? '确认全部并恢复' : '确认全部并继续' }}
        </button>
        <button
          class="secondary"
          v-if="req.mode !== 'pr' && flow.state !== 'review'"
          @click="viewResult"
        >
          <FolderCheck />查看目标分支
        </button>
        <button class="primary" v-if="out.link" @click="launch(out.link)">
          打开审核请求<ExternalLink />
        </button>
        <button
          class="primary"
          v-if="out.state === 'partial' && !out.needsRecovery && req.mode === 'push'"
          @click="retryPush"
        >
          重试推送
        </button>
        <button class="primary" v-if="followup" @click="followup.run()">
          {{ followup.title }}<ArrowRight />
        </button>
        <button class="primary" v-else-if="out.state === 'complete' && !out.link" @click="closeFlow">
          完成
        </button>
      </template>
    </div>
  </div>
</template>
