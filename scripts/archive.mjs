// Windows PowerShell 5.1 自带 .NET ZIP。使用 UTF-8 条目名，避免随系统代码页变化。
import { execFileSync } from 'node:child_process'
import { dirname, resolve } from 'node:path'
function archive(path, command, members = [], root = dirname(resolve(path)), prefix = '') {
  return execFileSync(
    'powershell.exe',
    [
      '-NonInteractive',
      '-NoProfile',
      '-Command',
      [
        "$ErrorActionPreference='Stop'",
        '[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)',
        'Add-Type -AssemblyName System.IO.Compression',
        'Add-Type -AssemblyName System.IO.Compression.FileSystem',
        command,
      ].join('\n'),
    ],
    {
      windowsHide: true,
      encoding: 'utf8',
      maxBuffer: 8 * 1024 * 1024,
      env: {
        ...process.env,
        FLOWDESK_ZIP: resolve(path),
        FLOWDESK_ARCHIVE_ROOT: root,
        FLOWDESK_PREFIX: prefix,
        FLOWDESK_FILES: JSON.stringify(members),
      },
    },
  )
}

export function writeZip(path, members, root, prefix) {
  archive(
    path,
    String.raw`
    $base=$env:FLOWDESK_ARCHIVE_ROOT
    $stream=[IO.File]::Open($env:FLOWDESK_ZIP, [IO.FileMode]::Create)
    try {
      $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create,$true,[Text.Encoding]::UTF8)
      try {
        foreach ($member in (ConvertFrom-Json -InputObject $env:FLOWDESK_FILES)) {
          $inputPath=[IO.Path]::Combine($base,$member)
          [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$inputPath,($env:FLOWDESK_PREFIX+$member))
        }
      } finally { $zip.Dispose() }
    } finally { $stream.Dispose() }
  `,
    members,
    root,
    prefix,
  )
}

export function zipEntries(path) {
  const rows = archive(
    path,
    String.raw`
    $zip=[IO.Compression.ZipFile]::OpenRead($env:FLOWDESK_ZIP)
    try {
      $results=foreach ($member in $zip.Entries) {
        if ($member.FullName.EndsWith('/')) {continue}
        $stream=$member.Open()
        try {
          $hash=(Get-FileHash -InputStream $stream -Algorithm SHA256).Hash.ToLowerInvariant()
          [pscustomobject]@{name=$member.FullName;hash=$hash}
        } finally { $stream.Dispose() }
      }
      ConvertTo-Json -InputObject @($results) -Compress
    } finally { $zip.Dispose() }
  `,
  )
  return JSON.parse(rows)
}
