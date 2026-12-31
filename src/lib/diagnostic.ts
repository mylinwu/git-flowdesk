import type { Boot, Snapshot } from './types'

// 仅从已知枚举、版本字段、布尔值和计数生成。绝不读取日志、错误文本或命令行原文。
export function diagnostic(boot: Boot, s: Snapshot) {
  const version = /^\d+\.\d+\.\d+$/.test(boot.version) ? boot.version : '开发版'
  const git =
    boot.git.match(/^git version (\d+(?:\.\d+){2,3}(?:\.windows\.\d+)?)(?:\s|$)/)?.[1] || '未知'
  const platform = ['windows', 'linux', 'macos'].includes(boot.platform) ? boot.platform : '其他'
  const arch = ['x86_64', 'x86', 'aarch64'].includes(boot.arch) ? boot.arch : '其他'
  const pref = s.repo.prefs
  const mode = ({ auto: '自动', low: '低风险', review: '集中确认' } as const)[pref.agentMode]
  const configured = boot.agents.find((a) => a.id === boot.store.agent.provider)
  const tool =
    configured && ['codex', 'claude', 'droid', 'qodercli'].includes(configured.id)
      ? configured.id
      : '其他'
  return [
    'FlowDesk ' + version + ' · ' + platform + ' ' + arch,
    'Git ' + git + ' · GitHub CLI ' + (boot.gh ? '可用' : '未识别'),
    '本地分支 ' +
      s.branches.filter((b) => !b.remote).length +
      ' · 远程跟踪分支 ' +
      s.branches.filter((b) => b.remote).length +
      ' · 远程仓库 ' +
      Object.keys(s.remotes).length,
    '工作树 ' +
      s.trees.length +
      ' · 未合并冲突 ' +
      s.trees.filter((t) => t.unmerged).length +
      ' · 共享依赖 ' +
      s.trees.filter((t) => t.info?.shared).length,
    'AI ' +
      (pref.aiDisabled
        ? '已关闭'
        : tool + ' ' + (configured?.detected ? '已识别' : '未识别') + ' · ' + mode),
  ].join('\n')
}
