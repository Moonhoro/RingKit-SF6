import { uiText } from './i18n';
import { useState } from 'react';
import { Download, ExternalLink } from 'lucide-react';
import { NexusText } from './translation';
import type { Info } from './nexus';
export type RemoteFile = {
  label?: string;
  id: number;
  name: string;
  kind: string;
  version?: string;
  slug?: string;
  primary?: boolean;
  size?: number;
  bytes?: number;
  kib?: number;
  description?: string;
  direct?: boolean;
};
export type Route = 'portal' | 'browser' | 'download';
export const archive = (s: string) => /^[^\\/]+\.(?:zip|7z|rar|pak)$/i.test(s);
export function options(data: Info | null, authorized: RemoteFile[]) {
  const choices: RemoteFile[] = [];
  for (const f of data?.files || []) {
    if (!['MAIN', 'OPTIONAL', 'MISCELLANEOUS', 'UPDATE', 'MISC'].includes(f.category)) continue;
    const direct = authorized.find((a) => a.id === f.fileId);
    const legacy = archive(f.uri || '');
    if (!direct && !legacy && !f.sqid) continue;
    if (!direct && !legacy && /\.[a-z0-9]{2,5}$/i.test(f.uri || '')) continue;
    choices.push({
      name: direct?.name || (legacy ? f.uri : ''),
      label: f.name,
      id: f.fileId,
      kind: f.category,
      version: f.version,
      slug: f.sqid,
      primary: !!Number(f.primary),
      bytes: Number(f.sizeInBytes) || direct?.bytes || undefined,
      kib: Number(f.size) || undefined,
      size: Number(f.sizeInBytes) || Number(f.size) * 1024,
      description: f.description?.replace(/<[^>]*>|\[\/?[a-z]+(?:=[^\]]*)?\]/gi, '').trim(),
      direct: !!direct,
    });
  }
  for (const f of authorized)
    if (
      !choices.some((x) => x.id === f.id) &&
      !['ARCHIVED', 'OLD_VERSION', 'DELETED', 'HIDDEN'].includes(f.kind)
    )
      choices.push({ ...f, direct: true });
  return choices.sort((a, b) => rank(b) - rank(a));
}
const title = (f: RemoteFile) => f.label || f.name;
const slot = (f: RemoteFile) =>
  Number(title(f).match(/\b(?:c|costume|outfit)\s*0?(\d{1,2})\b/i)?.[1] || 0);
const variant = (f: RemoteFile) =>
  /\bbarefoot\b/i.test(title(f))
    ? '赤脚版'
    : /\b(?:optional|patch|fix|addon|add-on)\b/i.test(title(f))
      ? '附加版'
      : '';
const rank = (f: RemoteFile) =>
  (f.kind === 'MAIN' ? 100 : 0) + (f.primary ? 50 : 0) + (slot(f) === 1 ? 10 : 0) - (variant(f) ? 4 : 0);
function description(f: RemoteFile) {
  const n = slot(f);
  const kind =
    (
      {
        MAIN: '主文件',
        OPTIONAL: '可选文件',
        UPDATE: '更新补丁',
        MISC: '其他文件',
        MISCELLANEOUS: '其他文件',
      } as Record<string, string>
    )[f.kind] || '下载文件';
  return [
    n ? '服装 ' + String(n).padStart(2, '0') : kind,
    variant(f) || (n && f.kind !== 'MAIN' ? kind : ''),
  ]
    .filter(Boolean)
    .join(' · ');
}
export function preferred(files: RemoteFile[]) {
  const mains = files.filter((f) => f.kind === 'MAIN');
  const primary = mains.filter((f) => f.primary);
  if (primary.length === 1) return primary[0];
  if (mains.length === 1) return mains[0];
  if (primary.length || !mains.every((f) => slot(f) > 0)) return;
  const standard = mains.filter((f) => slot(f) === 1 && !variant(f));
  if (standard.length === 1) return standard[0];
}
export function NexusFiles({
  files,
  external,
  reason,
  start,
}: {
  files: RemoteFile[];
  external: boolean;
  reason: string;
  start: (op: Route, f?: RemoteFile) => void;
}) {
  const [browser, setBrowser] = useState(external);
  const mains = files.filter((f) => f.kind === 'MAIN');
  const slots = mains.length > 1 && mains.every((f) => slot(f) > 0);
  const first = preferred(files);
  return (
    <>
      {files.length > 0 && (
        <div className="fileMode">
          <span>
            {uiText(
              slots
                ? '按游戏里的服装编号选一个'
                : mains.length === 1
                  ? '首次安装先选主文件'
                  : '选择要安装的文件',
            )}
          </span>
          <button className="link" onClick={() => setBrowser(!browser)}>
            {uiText(browser ? '改用应用内下载' : '改用外部浏览器')}
            <ExternalLink />
          </button>
        </div>
      )}
      {files.map((f) => (
        <button
          key={f.id}
          className={'file fileChoice ' + (f === first ? 'preferred' : '')}
          onClick={() => start(browser ? 'browser' : f.direct ? 'download' : 'portal', f)}
        >
          <div>
            <div className="fileHead">
              <b>{uiText(description(f))}</b>
              {f === first && <em>{uiText('推荐')}</em>}
              <span className="space" />
              <span>
                {[f.version ? 'v' + f.version : '', f.size ? (f.size / 1048576).toFixed(1) + ' MB' : '']
                  .filter(Boolean)
                  .join(' · ')}
              </span>
            </div>
            <div className="fileLabel">{title(f)}</div>
            {f.description && (
              <small>
                <NexusText text={f.description.slice(0, 350)} />
              </small>
            )}
          </div>
          {browser ? <ExternalLink /> : <Download />}
        </button>
      ))}
      {reason && <p>{uiText(reason)}</p>}
      {files.length > 0 && (browser || files.some((f) => !f.direct)) && (
        <p>{uiText('在 N 网登录后点 Slow Download（慢速下载），确认后自动导入。')}</p>
      )}
      {!files.length && (
        <div className="actions">
          <button onClick={() => start('portal')}>{uiText('在 N 网选文件')}</button>
          <button onClick={() => start('browser')}>
            {uiText('外部浏览器 ')}
            <ExternalLink />
          </button>
        </div>
      )}
    </>
  );
}
