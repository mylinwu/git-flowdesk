import { homedir } from 'node:os'
import { resolve } from 'node:path'

// 构建器产生的源码位置可能包含开发机器用户名。保留相对位置用于诊断。
export const paths = [
  ...new Set(
    [process.cwd(), homedir(), process.env.USERPROFILE, process.env.CARGO_HOME, process.env.RUSTUP_HOME]
      .filter(Boolean)
      .map((p) => resolve(p))
      .filter((p) => p.length > 4),
  ),
]
export function checkBinary(bytes) {
  for (const prefix of paths) {
    for (const variant of new Set([
      prefix,
      prefix.replaceAll('\\', '/'),
      prefix.replaceAll('/', '\\'),
    ])) {
      if (['utf8', 'utf16le'].some((enc) => bytes.indexOf(Buffer.from(variant, enc)) !== -1))
        throw Error('构建产物含有当前机器的个人路径，请检查 Rust 路径映射。')
    }
  }
  if (bytes.indexOf(Buffer.from('C:\\Users\\')) >= 0 || bytes.indexOf(Buffer.from('C:/Users/')) >= 0)
    throw Error('构建产物仍含有用户目录前缀，已暂停整理交付物。')
}
