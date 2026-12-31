<script setup lang="ts">
import { ArchiveRestore } from '@lucide/vue'
import { prefs } from '../lib/desk'
import type { StashPreview } from '../lib/types'

defineProps<{ preview: StashPreview }>()
</script>
<template>
  <div class="notice" :class="{ caution: preview.sensitive }" data-id="auto-shelf">
    <ArchiveRestore />
    <div class="break">
      <strong>自动搁置并恢复 {{ preview.count }} 个改动</strong>
      <span v-if="preview.staged"> · 已暂存 {{ preview.staged }}</span>
      <span v-if="preview.untracked"> · 未跟踪 {{ preview.untracked }}</span>
      <div>
        只操作 {{ preview.site.branch }} 所在的工作树，保留原暂存范围。{{
          prefs?.aiDisabled
            ? '恢复冲突时会停下并保留搁置。'
            : prefs?.agentMode === 'review'
              ? '恢复冲突由 AI 批量处理后集中确认。'
              : '恢复冲突由 AI 批量处理，无法解决时保留搁置。'
        }}
      </div>
      <div v-if="preview.sensitive">
        {{ preview.sensitive }} 个可能敏感的文件将写入本地 Git 对象库，不发送给 AI。
      </div>
    </div>
  </div>
</template>
