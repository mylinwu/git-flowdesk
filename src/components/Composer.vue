<script setup lang="ts">
import { computed } from 'vue'
import {
  Sparkles,
  RotateCcw,
  Check,
  ChevronDown,
  LoaderCircle,
  Info,
  Square,
  GitBranchPlus,
} from '@lucide/vue'
import { protectedName } from '../lib/format'
import {
  desk,
  current,
  dialog,
  edits,
  commitBlock,
  generate,
  generating,
  commit,
  reason,
  invalidMessage,
  selected,
  staleDraft,
  usePreviousDraft,
  stop,
  currentAgent,
  prefs,
  settings,
  riskySelection,
  finishing,
} from '../lib/desk'
const canCarry = computed(() => {
  const t = current.value?.tree
  return (
    t?.oid && !t.locked && (!t.branch || protectedName(t.branch)) && desk.working && !desk.working.busy
  )
})
const warn = computed(() =>
  riskySelection.value
    ? '包含可能有凭据的文件，请确认提交范围。AI 生成已暂停。'
    : invalidMessage.value
      ? '请以 type(scope): 摘要 或 type: 摘要 开头。'
      : staleDraft.value
        ? '改动或选区已变化，建议重新生成。'
        : canCarry.value
          ? '当前目录无法直接提交，可保留全部改动新建任务分支。'
          : commitBlock.value && selected.value.length
            ? commitBlock.value
            : '',
)
function updateText(e: Event) {
  edits.value.text = (e.target as HTMLTextAreaElement).value
  edits.value.aiStamp = ''
}
</script>
<template>
  <div class="composer">
    <div v-if="warn" class="sub-warn">
      <Info /><span>{{ warn }}</span>
      <button
        class="link-btn"
        v-if="staleDraft && !invalidMessage"
        data-id="keep-draft"
        @click="edits.aiStamp = ''"
      >
        沿用说明
      </button>
    </div>
    <div class="message-editor">
      <textarea
        rows="3"
        data-id="message"
        :disabled="desk.busy === '提交更改'"
        :value="edits.text"
        @input="updateText"
        spellcheck="false"
        placeholder="输入提交说明，或让 AI 根据所选差异生成"
      ></textarea>
      <div class="row editor-actions">
        <span class="muted">已选 {{ selected.length }} 个文件</span>
        <span class="spacer"></span>
        <button
          v-if="edits.previous"
          class="icon-btn sm"
          title="交换上次草稿"
          @click="usePreviousDraft"
        >
          <RotateCcw />
        </button>
        <button class="ai-btn" v-if="prefs?.aiDisabled" data-id="ai-off" @click="settings('agent')">
          AI 已关闭
        </button>
        <button
          class="ai-btn"
          v-else-if="!generating"
          :disabled="!!reason || !!desk.busy || riskySelection"
          :title="
            reason || '使用 ' + currentAgent?.name + ' 生成说明，所选差异可能传至模型服务  Ctrl+Shift+G'
          "
          data-id="ai"
          @click="generate"
        >
          <Sparkles />AI 生成
        </button>
        <button v-else class="ai-btn" @click="stop" :disabled="desk.stopping">
          <LoaderCircle class="spin" />生成中<Square :size="10" fill="currentColor" />
        </button>
      </div>
    </div>
    <div class="commit-row" v-if="canCarry">
      <button
        class="primary full"
        data-id="carry"
        :disabled="!!desk.busy || desk.pending.work"
        @click="dialog('carry')"
      >
        <GitBranchPlus />带改动新建分支
      </button>
    </div>
    <div class="commit-row" v-else>
      <button
        class="primary"
        data-id="commit"
        :title="commitBlock || '提交到 ' + current?.name + '  Ctrl+Enter'"
        :disabled="!!desk.busy || !!commitBlock || invalidMessage || !edits.text.trim()"
        @click="commit()"
      >
        <LoaderCircle class="spin" v-if="desk.busy === '提交更改'" /><Check v-else />{{
          edits.previewPush
            ? '提交并预览推送'
            : finishing
              ? '完成合并提交'
              : edits.stage
                ? '提交暂存区'
                : '提交'
        }}<kbd v-if="!edits.previewPush && !edits.stage">Ctrl ↵</kbd>
      </button>
      <label class="commit-other" title="提交后的操作"
        ><ChevronDown /><select v-model="edits.previewPush" aria-label="提交后的操作">
          <option :value="false">仅本地提交</option>
          <option :value="true">提交后预览推送</option>
        </select></label
      >
    </div>
  </div>
</template>
