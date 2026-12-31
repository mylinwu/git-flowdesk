import DOMPurify from 'dompurify'
import hljs from 'highlight.js/lib/core'
import typescript from 'highlight.js/lib/languages/typescript'
import javascript from 'highlight.js/lib/languages/javascript'
import xml from 'highlight.js/lib/languages/xml'
import json from 'highlight.js/lib/languages/json'
import css from 'highlight.js/lib/languages/css'
import rust from 'highlight.js/lib/languages/rust'
import python from 'highlight.js/lib/languages/python'
import java from 'highlight.js/lib/languages/java'
import sql from 'highlight.js/lib/languages/sql'
import yaml from 'highlight.js/lib/languages/yaml'
import plaintext from 'highlight.js/lib/languages/plaintext'
import { Diff2HtmlUI } from 'diff2html/lib/ui/js/diff2html-ui-base'
import { createPatch } from 'diff'
for (const [key, lang] of Object.entries({
  typescript,
  javascript,
  xml,
  json,
  css,
  rust,
  python,
  java,
  sql,
  yaml,
  plaintext,
}))
  hljs.registerLanguage(key, lang)
export function asPatch(path: string, from: string, to: string) {
  return createPatch(path, from, to, '', '', { context: 4 })
}
export function renderDiff(el: HTMLElement, content: string, split: boolean) {
  // 先清洗差异 HTML，再让第三方库为代码节点着色。文件头由 Vue 以纯文本显示。
  const small = content.length < 150000
  const ui = new Diff2HtmlUI(
    el,
    content,
    {
      drawFileList: false,
      outputFormat: split ? 'side-by-side' : 'line-by-line',
      renderNothingWhenEmpty: true,
      matching: small ? 'lines' : 'none',
      diffStyle: 'word',
      wrapLines: true,
      matchingMaxComparisons: 1800,
      maxLineLengthHighlight: 1200,
      highlightBudget: 65000,
      highlightLanguages: new Map([
        ['vue', 'xml'],
        ['tsx', 'typescript'],
        ['jsx', 'javascript'],
      ]),
    },
    hljs,
  )
  const clean = DOMPurify.sanitize(ui.diffHtml, {
    RETURN_DOM_FRAGMENT: true,
    ALLOWED_TAGS: ['div', 'span', 'table', 'tbody', 'tr', 'td', 'colgroup', 'col', 'ins', 'del', 'br'],
    ALLOWED_ATTR: ['class', 'data-lang', 'colspan'],
    ALLOW_DATA_ATTR: false,
  })
  if (!clean) return false
  for (const header of clean.querySelectorAll('.d2h-file-header')) header.remove()
  el.replaceChildren(clean)
  if (small) ui.highlightCode()
  ui.synchronisedScroll()
  return !!el.querySelector('td')
}
