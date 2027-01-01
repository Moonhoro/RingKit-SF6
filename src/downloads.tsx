import { uiText } from './i18n';
import { HistoryName } from './translation';
import { useEffect, useRef, useState } from 'react';
import { run, type Transfer, type Batch, type State } from './bridge';
import { isPak, formatBytes } from './library';
import { listen } from '@tauri-apps/api/event';
import {
  Check,
  ChevronRight,
  Download,
  FolderOpen,
  Hourglass,
  Pause,
  Play,
  RotateCw,
  X,
  AlertCircle,
} from 'lucide-react';

type Source = {
  autoConfirm?: boolean;
  bytes?: number;
  kib?: number;
  skipLocal?: boolean;
  op: 'download' | 'portal' | 'import' | 'browser' | 'pick';
  nexus: number;
  title: string;
  destination: string;
  ticket?: string;
  slug?: string;
  saved?: string;
  upgrade?: string;
  file?: number;
  version?: string;
  name?: string;
  paths?: string[];
};
type Status =
  | 'paused'
  | 'queued'
  | 'waiting'
  | 'active'
  | 'confirm'
  | 'pending'
  | 'done'
  | 'error'
  | 'canceled';
type Task = Source & {
  id: number;
  status: Status;
  detail: string;
  since: number;
  progress?: Transfer;
  ids?: string[];
};
type Library = Pick<State, 'ready' | 'valid' | 'mods'>;
const live = (t: Task) => ['queued', 'active', 'waiting'].includes(t.status);
const isFinished = (t: Task) => ['done', 'canceled'].includes(t.status);
const percent = (p?: Transfer) =>
  p && p.total > 0 ? Math.min(100, Math.floor((p.done * 100) / p.total)) + '%' : '';
const statusText: Record<Status, string> = {
  queued: '排队中',
  paused: '已暂停',
  active: '准备中',
  waiting: '等待浏览器',
  confirm: '待确认',
  pending: '待处理',
  done: '已安装',
  error: '失败',
  canceled: '已取消',
};
const label = (t: Task) =>
  t.status === 'active' ? t.progress?.phase || statusText.active : statusText[t.status];
const key = 'ringkit.downloads.v1';
function restore(): Task[] {
  try {
    const saved: Task[] = JSON.parse(localStorage.getItem(key) || '[]');
    return saved.map((t) => {
      if (t.ids?.length && live(t)) return { ...t, status: 'pending', detail: '请检查启用状态' };
      if (live(t) || t.status === 'paused') {
        if (
          t.op === 'download' &&
          (!t.progress || ['下载中', '请求下载链接'].includes(t.progress.phase))
        )
          return { ...t, status: 'paused', detail: '' };
        return { ...t, status: 'error', detail: '上次任务中断，请检查模组库后重试' };
      }
      return t;
    });
  } catch {
    return [];
  }
}
let next = Date.now();

export function useDownloads(library: Library, sync: () => Promise<Library>, note: (s: string) => void) {
  const [tasks, setTasks] = useState<Task[]>(restore);
  const [parallel, setParallel] = useState(Number(localStorage.getItem('ringkit.parallel')) || 1);
  const [limit, setLimit] = useState(Number(localStorage.getItem('ringkit.limit')) || 0);
  const active = useRef(new Set<number>());
  const canceling = useRef(new Set<number>());
  const list = useRef<Task[]>(tasks);
  const mounted = useRef(false);
  function change(fn: (tasks: Task[]) => Task[]) {
    const updated = fn(list.current);
    list.current = updated;
    setTasks(updated);
    try {
      localStorage.setItem(
        key,
        JSON.stringify(updated, (_, v) =>
          typeof v === 'string' ? v.replace(/https?:\/\/[^\s]+/gi, '[链接]') : v,
        ),
      );
    } catch {
      note('无法保存下载历史，请清除已结束的任务');
    }
  }
  function patch(id: number, fields: Partial<Task>) {
    change((all) => all.map((t) => (t.id === id ? { ...t, ...fields } : t)));
  }
  function enqueue(source: Source) {
    if (
      list.current.some(
        (t) => (live(t) || t.status === 'paused') && t.nexus === source.nexus && t.file === source.file,
      )
    ) {
      note('该文件已在下载队列中');
      return;
    }
    const { op, nexus } = source;
    const id = next++;
    const task: Task = {
      ...source,
      id,
      status: op === 'browser' ? 'waiting' : 'queued',
      detail: '',
      since: Date.now(),
      progress: undefined,
      ids: undefined,
    };
    change((ts) => [...ts, task]);
    if (op === 'browser')
      run('web', { target: 'files', nexus, file: task.file }).catch((e) =>
        patch(id, { status: 'error', detail: String(e) }),
      );
    note('已加入下载队列');
  }
  const count = tasks.filter(live).length;
  useEffect(() => {
    void run('background', { active: count > 0 });
  }, [count > 0]);
  useEffect(() => {
    mounted.current = true;
    const sub = listen<Transfer>('ringkit-progress', ({ payload: p }) => {
      if (!p.task || !active.current.has(p.task) || canceling.current.has(p.task)) return;
      change((all) =>
        all.map((t) =>
          t.id === p.task && t.status === 'active'
            ? { ...t, progress: { ...p, name: p.name || t.progress?.name || t.name || '' } }
            : t,
        ),
      );
    });
    return () => {
      mounted.current = false;
      sub.then((f) => f());
    };
  }, []);
  // Monitor only matching browser downloads started after the user's request.
  useEffect(() => {
    const previous = new Map<number, string>();
    let polling = false;
    const timer = window.setInterval(async () => {
      if (polling) return;
      polling = true;
      try {
        for (const t of list.current.filter((t) => t.status === 'waiting')) {
          try {
            if (Date.now() - t.since > 1800000) throw Error('等待超时，请重新下载或拖入压缩包。');
            const match = await run<{ path: string; size: number } | null>('watch', {
              since: t.since,
              nexus: t.nexus,
              slug: t.slug,
              name: t.name,
              task: t.id,
              destination: t.destination,
            });
            if (!match?.size || !list.current.some((x) => x.id === t.id && x.status === 'waiting'))
              continue;
            const tag = match.path + match.size;
            if (previous.get(t.id) === tag) {
              patch(t.id, { status: 'queued', op: 'import', paths: [match.path] });
              previous.delete(t.id);
            } else previous.set(t.id, tag);
          } catch (e) {
            if (list.current.some((x) => x.id === t.id && x.status === 'waiting'))
              patch(t.id, { status: 'error', detail: String(e) });
          }
        }
      } finally {
        polling = false;
      }
    }, 2300);
    return () => clearInterval(timer);
  }, []);
  async function perform(t: Task) {
    const { id, nexus, op, file, name, paths, destination } = t;
    active.current.add(id);
    patch(id, { status: 'active' });
    let ids: string[] = [];
    try {
      const batch = await run<Batch>(t.saved ? 'installSaved' : op, {
        saved: t.saved,
        reuse: !t.skipLocal && !t.ticket && !!t.file && !t.saved,
        bytes: t.bytes,
        kib: t.kib,
        slug: t.slug,
        task: id,
        nexus,
        file,
        name,
        paths,
        destination,
        archive: true,
        limit,
        ticket: t.ticket,
        version: t.version,
      });
      ids = batch.ids;
      if (batch.reused) note('已使用本地安装包');
      if (batch.saved && batch.errors.length) {
        patch(id, {
          status: 'error',
          saved: batch.saved,
          detail: '已保存 ' + batch.saved + '。' + batch.errors.join('\n'),
        });
        return;
      }
      if (batch.errors.length) throw Error(batch.errors.join('\n'));
      if (!ids.length) {
        patch(id, { status: 'canceled' });
        return;
      }
      patch(id, { ids });
      const state = await sync();
      const pak = isPak(state.mods.find((m) => m.id === ids[0]));
      if (ids.length > 1 || !state.valid || pak || !state.ready) {
        patch(id, {
          status: 'pending',
          detail:
            ids.length > 1
              ? '请选择要启用的版本'
              : !state.valid
                ? '请先设置游戏目录'
                : pak
                  ? '请确认 PAK 来源及兼容性'
                  : '需要配置加载器',
        });
        return;
      }
      if (t.upgrade) {
        await run('upgrade', { old: t.upgrade, id: ids[0] });
        await sync();
        patch(id, { status: 'done', detail: '' });
        return;
      }
      const result = await run<{ conflicts: string[] } | null>('toggle', {
        task: id,
        id: ids[0],
        enableOnly: true,
      });
      if (result?.conflicts) {
        patch(id, { status: 'pending', detail: '与 ' + result.conflicts.join('、') + ' 冲突' });
        return;
      }
      await sync();
      patch(id, { status: 'done', detail: '' });
    } catch (e) {
      const detail = String(e).replace(/^Error: /, '');
      if (detail.includes('下载已暂停')) patch(id, { status: 'paused', detail: '' });
      else if (detail.includes('网页确认') && op === 'download' && !t.saved) {
        if (t.autoConfirm && !t.ticket && !canceling.current.has(id)) {
          void discard(t).catch((e) => note(String(e)));
          patch(id, { op: 'portal', status: 'queued', progress: undefined, detail: '' });
        } else patch(id, { status: 'confirm', detail: '需要 N 网授权' });
      } else if (/已取消下载|已关闭 N 网确认窗口/.test(detail))
        patch(id, { status: 'canceled', detail: '' });
      else patch(id, { status: ids.length ? 'pending' : 'error', detail });
    } finally {
      active.current.delete(id);
      canceling.current.delete(id);
      if (mounted.current) change((ts) => [...ts]);
    }
  }
  useEffect(() => {
    for (const t of list.current.filter((t) => t.status === 'queued')) {
      if (active.current.size >= parallel) break;
      const running = list.current.filter((x) => active.current.has(x.id));
      if (running.length && (t.op !== 'download' || running.some((x) => x.op !== 'download'))) break;
      if (running.some((x) => x.name === t.name && x.destination === t.destination)) continue;
      void perform(t);
    }
  }, [tasks, parallel]);
  useEffect(() => {
    if (!list.current.some((t) => t.status === 'pending')) return;
    change((all) =>
      all.map((t) =>
        t.status === 'pending' && t.ids?.some((id) => library.mods.some((m) => m.id === id && m.on))
          ? { ...t, status: 'done', detail: '' }
          : t,
      ),
    );
  }, [library.mods]);
  async function pause(t: Task) {
    try {
      if (t.status === 'queued') {
        patch(t.id, { status: 'paused' });
        return;
      }
      if (t.status === 'paused' && (t.op !== 'portal' || !active.current.has(t.id))) {
        patch(t.id, { status: 'queued', detail: '' });
        return;
      }
      const pausing = t.status === 'active';
      await run(pausing ? 'pause' : 'resume', { task: t.id });
      if (t.op === 'portal' && active.current.has(t.id))
        patch(t.id, {
          status: pausing ? 'paused' : 'active',
          detail: pausing ? '继续或取消后，队列将继续运行' : '',
        });
    } catch (e) {
      note(String(e));
    }
  }
  async function discard(t: Task) {
    if (t.op === 'download' && !t.saved)
      await run('discard', { task: t.id, destination: t.destination });
  }
  function dismiss(t: Task) {
    discard(t)
      .then(() => change((ts) => ts.filter((x) => x.id !== t.id)))
      .catch((e) => note(String(e)));
  }
  function cancel(t: Task) {
    if (active.current.has(t.id)) {
      canceling.current.add(t.id);
      patch(t.id, { detail: '正在取消…' });
      run('cancel', { task: t.id }).catch((e) => {
        canceling.current.delete(t.id);
        patch(t.id, { detail: String(e) });
      });
    } else
      discard(t)
        .then(() => patch(t.id, { status: 'canceled', detail: '' }))
        .catch((e) => note(String(e)));
  }
  function retry(t: Task, op: Source['op'] = t.op) {
    if (op === t.op && t.saved) {
      patch(t.id, { status: 'queued', detail: '', progress: undefined });
      return;
    }
    if (op === 'download') {
      if (
        list.current.some(
          (x) =>
            x.id !== t.id &&
            (live(x) || x.status === 'paused') &&
            t.nexus === x.nexus &&
            t.file === x.file,
        )
      ) {
        note('该文件已在下载队列中');
        return;
      }
      patch(t.id, { status: 'queued', detail: '', progress: undefined });
      return;
    }
    if (t.op === 'download') void discard(t).catch((e) => note(String(e)));
    change((ts) => ts.filter((x) => x.id !== t.id));
    enqueue({
      ...t,
      op,
      saved: undefined,
      upgrade: op === 'pick' ? undefined : t.upgrade,
    });
  }
  const running =
    tasks.find((t) => active.current.has(t.id) && t.status === 'paused') ||
    tasks.find((t) => t.status === 'active') ||
    tasks.find(live);
  const attention = tasks.filter((t) => ['confirm', 'pending', 'error', 'paused'].includes(t.status));
  return {
    tasks,
    parallel,
    limit,
    concurrency: (n: number) => {
      localStorage.setItem('ringkit.parallel', String(n));
      setParallel(n);
    },
    rate: (n: number) => {
      localStorage.setItem('ringkit.limit', String(n));
      setLimit(n);
      void run('rate', { limit: n }).catch((e) => note(String(e)));
    },
    count,
    running,
    attention,
    cancel,
    pause,
    enqueue,
    retry,
    redownload: (t: Task) =>
      patch(t.id, {
        saved: undefined,
        skipLocal: true,
        status: 'queued',
        progress: undefined,
        detail: '',
      }),
    clear: () => change((ts) => ts.filter((t) => !isFinished(t))),
    dismiss,
  };
}
type Queue = ReturnType<typeof useDownloads>;
export function MiniTransfer({ queue: q, open }: { queue: Queue; open: () => void }) {
  const t = q.running || q.attention[0];
  if (!t) return null;
  const p = t.status === 'active' || t.status === 'paused' ? t.progress : undefined;
  return (
    <button className="miniTransfer" onClick={open}>
      <Download />
      <b>{uiText(label(t))}</b>
      <span>
        <HistoryName name={t.title} />
      </span>
      {p && (
        <>
          <progress max={p.total || 1} value={p.total ? p.done : undefined} />
          <b>{percent(p) || (p.done ? formatBytes(p.done) : '')}</b>
        </>
      )}
      {q.count > 1 && (
        <small>
          {uiText('另有 ')}
          {q.count - 1}
          {uiText(' 项')}
        </small>
      )}
      <ChevronRight />
    </button>
  );
}
export function Downloads({
  queue: q,
  reselect,
  resolve,
  openFolder,
  manageArchives,
}: {
  manageArchives: () => void;
  queue: Queue;
  reselect: (id: number, title: string) => void;
  resolve: (ids: string[]) => void;
  openFolder: () => void;
}) {
  return (
    <>
      <div className="row queueHeader">
        <h1>{uiText('下载管理')}</h1>
        <select
          title={uiText('直连并发数')}
          aria-label={uiText('直连并发数')}
          value={q.parallel}
          onChange={(e) => q.concurrency(+e.target.value)}
        >
          {[1, 2, 3].map((n) => (
            <option key={n} value={n}>
              {n}
              {uiText(' 个直连任务 ')}
            </option>
          ))}
        </select>
        <select
          title={uiText('每个直连任务限速')}
          aria-label={uiText('每个直连任务限速')}
          value={q.limit}
          onChange={(e) => q.rate(+e.target.value)}
        >
          {[0, 256, 512, 1024, 2048, 5120, 10240].map((n) => (
            <option key={n} value={n}>
              {n ? (n < 1024 ? n + ' KB/s' : n / 1024 + ' MB/s') : '不限速'}
            </option>
          ))}
        </select>
        <div className="space" />
        {q.tasks.some(isFinished) && (
          <button className="link" onClick={q.clear}>
            {uiText('清除已结束 ')}
          </button>
        )}
        <button onClick={manageArchives}>{uiText('管理安装包')}</button>
        <button onClick={openFolder}>
          <FolderOpen />
          {uiText('下载目录 ')}
        </button>
      </div>
      {q.count > 0 && <p className="queueInfo">{uiText('有任务时关闭主窗口会最小化，下载将继续。')}</p>}
      {!q.tasks.length && <div className="empty">{uiText('暂无下载任务')}</div>}
      {[...q.tasks]
        .sort((a, b) => rank(a) - rank(b))
        .map((t) => {
          const p = t.status === 'active' || t.status === 'paused' ? t.progress : undefined;
          const interruptible =
            !t.saved &&
            (!p || ['下载中', '等待 N 网确认', '请求下载链接'].includes(p.phase)) &&
            t.op !== 'import' &&
            t.op !== 'pick';
          const active = t.status === 'active';
          return (
            <div className={'queueRow ' + t.status} key={t.id}>
              <div className="taskIcon">
                {active ? (
                  <Download />
                ) : t.status === 'done' ? (
                  <Check />
                ) : live(t) ? (
                  <Hourglass />
                ) : (
                  <AlertCircle />
                )}
              </div>
              <div className="taskBody">
                <div className="taskHeading">
                  <b title={uiText(t.title)}>
                    <HistoryName name={t.title} />
                  </b>
                  <span>
                    {uiText(t.saved && t.status === 'error' ? '安装失败' : label(t))} {percent(p)}
                  </span>
                </div>
                {(active || t.status === 'paused') && (
                  <progress
                    aria-label={uiText(label(t))}
                    max={p?.total || 1}
                    value={p?.total ? p.done : undefined}
                  />
                )}
                <div className="taskData">
                  <span>
                    {isFinished(t)
                      ? new Date(t.since).toLocaleString('zh-CN', { hour12: false }) +
                        '　' +
                        (t.progress?.name || t.name || '')
                      : t.detail || p?.name || t.name || t.destination}
                  </span>
                  {p && p.done > 0 && (
                    <span>
                      {formatBytes(p.done)}
                      {p.total ? ' / ' + formatBytes(p.total) : ''}
                    </span>
                  )}
                </div>
                {(active || t.detail || t.name || isFinished(t)) && (
                  <small title={uiText(t.destination)}>{t.destination}</small>
                )}
              </div>
              <div className="taskOps">
                {t.status === 'waiting' && (
                  <button onClick={() => q.retry(t, 'pick')}>{uiText('选择文件')}</button>
                )}
                {t.status === 'confirm' && (
                  <button className="primary" onClick={() => q.retry(t, 'portal')}>
                    {uiText('前往确认 ')}
                  </button>
                )}
                {p?.phase === '等待 N 网确认' && (
                  <button onClick={() => run('confirm', { task: t.id }).catch(() => {})}>
                    {uiText('显示窗口 ')}
                  </button>
                )}
                {((t.status === 'error' && t.op !== 'browser') || t.status === 'confirm') &&
                  t.nexus > 0 && (
                    <button onClick={() => q.retry(t, 'browser')}>{uiText('浏览器下载')}</button>
                  )}
                {t.status === 'pending' && (
                  <button className="primary" onClick={() => resolve(t.ids || [])}>
                    {uiText('处理 ')}
                  </button>
                )}
                {t.status === 'error' &&
                  t.saved &&
                  t.file &&
                  !t.ticket &&
                  ['portal', 'download'].includes(t.op) && (
                    <button onClick={() => q.redownload(t)}>{uiText('重新下载')}</button>
                  )}
                {t.status === 'error' && t.nexus > 0 && !t.saved && !t.file && t.op === 'portal' ? (
                  <button className="primary" onClick={() => reselect(t.nexus, t.title)}>
                    {uiText('重新选文件 ')}
                  </button>
                ) : (
                  t.status === 'error' && (
                    <button onClick={() => q.retry(t)}>
                      <RotateCw />
                      {uiText(t.saved ? '重试安装' : '重试')}
                    </button>
                  )
                )}
                {(t.status === 'queued' ||
                  t.status === 'paused' ||
                  (active && p?.phase === '下载中' && ['download', 'portal'].includes(t.op))) && (
                  <button
                    title={uiText(t.status === 'paused' ? '继续下载' : '暂停下载')}
                    onClick={() => q.pause(t)}
                  >
                    {t.status === 'paused' ? (
                      <>
                        <Play />
                        {uiText('继续 ')}
                      </>
                    ) : (
                      <>
                        <Pause />
                        {uiText('暂停 ')}
                      </>
                    )}
                  </button>
                )}
                {(live(t) || t.status === 'paused') && (!active || interruptible) && (
                  <button
                    disabled={t.detail === '正在取消…'}
                    className="icon"
                    title={uiText('取消下载')}
                    onClick={() => q.cancel(t)}
                  >
                    <X />
                  </button>
                )}
                {!live(t) && t.status !== 'paused' && (
                  <button className="icon" title={uiText('移除记录')} onClick={() => q.dismiss(t)}>
                    <X />
                  </button>
                )}
              </div>
            </div>
          );
        })}
    </>
  );
}
function rank(t: Task) {
  return t.status === 'active' ? 0 : live(t) ? 1 : isFinished(t) ? 3 : 2;
}
