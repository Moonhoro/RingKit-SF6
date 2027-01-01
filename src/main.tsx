import { uiText, currentLanguage, setLanguage } from './i18n';
import { Account, useAccount } from './Account';
import { NexusFiles, preferred, options, archive, type RemoteFile } from './NexusFiles';
import { Gallery, Studio, Recovery } from './studio';
import { Language, LanguageSwitch, NexusText, fighters, cachedName } from './translation';
import { Wardrobe, Summary, Updates, Metadata, Profiles, useUpdates } from './features';
import { Downloads, MiniTransfer, useDownloads } from './downloads';
import { useStored } from './useStored';
import { details } from './nexus';
import { type Plan, formatBytes, isPak, modVersion } from './library';
import React, { useEffect, useState, useRef } from 'react';
import { createRoot } from 'react-dom/client';
import { listen } from '@tauri-apps/api/event';
import {
  run,
  type Args,
  type Batch,
  type Local,
  type Online,
  type State,
  type Transfer,
} from './bridge';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import * as Dialog from '@radix-ui/react-dialog';
import {
  ArrowRight,
  Heart,
  Pencil,
  Shirt,
  Layers,
  Archive,
  Box,
  Check,
  ChevronLeft,
  ChevronRight,
  Compass,
  Download,
  ExternalLink,
  Folder,
  FolderOpen,
  Gamepad2,
  Layers3,
  LoaderCircle,
  Play,
  Plus,
  Power,
  RotateCcw,
  RotateCw,
  RefreshCw,
  Search,
  Settings2,
  Trash2,
  Upload,
  X,
  ShieldCheck,
  HardDrive,
} from 'lucide-react';
import './style.css';

type ArchiveItem = { name: string; size: number; modified: string; nexus: number };
type Modal = {
  destructive?: boolean;
  title: React.ReactNode;
  body: React.ReactNode;
  action?: string;
  go?: () => void;
};
function Stick() {
  return (
    <svg className="stick" viewBox="0 0 354 204" fill="none" strokeLinejoin="round" aria-hidden>
      <path
        d="M19 158L145 24H177L52 158Z M81 158L207 24H216L90 158Z M233 173L349 50L344 84L262 173Z"
        fill="#404c31"
      />
      <path d="M28 134L202 70L324 107V130L151 192L28 157Z" fill="#10120f" />
      <g stroke="#080a0c" strokeWidth="4">
        <path d="M28 125L197 65L318 99V123L150 183L28 149Z" fill="#414551" />
        <path d="M150 158L318 99V123L150 183Z" fill="#282b32" />
        <path d="M28 125L196 65L318 99L150 159Z" fill="#e3e7e0" />
      </g>
      <path d="M40 125L195 70L249 85L94 140Z" fill="#bcea48" />
      <path d="M129 143L267 94L277 97L140 146Z M146 148L284 99L288 100L151 150Z" fill="#919a91" />
      <path d="M44 140L76 149M44 145L76 154" stroke="#0d1014" strokeWidth="2" />
      <ellipse cx="116" cy="116" rx="27" ry="8" fill="#181c1a" />
      <ellipse cx="116" cy="113" rx="21" ry="6" fill="#585f57" />
      <path d="M116 60V114" stroke="#121416" strokeWidth="13" />
      <path d="M115 60V110" stroke="white" strokeWidth="4" />
      <circle cx="116" cy="52" r="27" fill="#82ae2b" stroke="#0a0d08" strokeWidth="4" />
      <ellipse cx="114" cy="48" rx="22" ry="20" fill="#cbfc51" />
      <path d="M100 46Q104 35 115 35" stroke="white" strokeWidth="5" strokeLinecap="round" />
      <path
        d="M67 69L60 71L52 63H59L55 54L70 62H64Z M284 40L288 52L300 56L288 60L284 72L280 60L268 56L280 52Z M314 38L316 44L322 46L316 48L314 54L312 48L306 46L312 44Z"
        fill="#cafa55"
      />
      <path d="M235 142L251 136M257 134L266 131" stroke="#cafa55" strokeWidth="4" />
      {[
        [156, 95],
        [185, 85],
        [214, 79],
        [242, 84],
        [181, 109],
        [210, 99],
        [239, 93],
        [267, 98],
      ].map(([x, y], i) => (
        <g key={i}>
          <ellipse cx={x} cy={y + 6} rx="12.5" ry="6.5" fill="#080b0c" />
          <ellipse
            cx={x}
            cy={y + 2}
            rx="12.5"
            ry="6"
            stroke="#0b0d0e"
            strokeWidth="2"
            fill={i % 4 ? '#4d535f' : '#cafa55'}
          />
        </g>
      ))}
    </svg>
  );
}
function Cover({ url, fit }: { url: string; fit?: boolean }) {
  const [bad, setBad] = useState('');
  return url && bad !== url ? (
    <img
      className={fit ? 'recipeCover' : undefined}
      src={url}
      loading="lazy"
      onError={() => setBad(url)}
      alt=""
      draggable={false}
    />
  ) : (
    <div className="art">
      <Box size={38} />
    </div>
  );
}
function Market({
  home,
  favorites = [],
  show,
  mods,
  web,
}: {
  home: boolean;
  favorites?: Online[];
  show: (m: Online) => void;
  mods: Local[];
  web: () => void;
}) {
  const [order, orderBy] = useState(''),
    [category, categorize] = useState('');
  const history = Object.entries(fighters)
    .map(([cn, en]) => ({
      cn,
      score:
        mods.filter((m) => m.group.startsWith(cn)).length +
        2 * favorites.filter((m) => m.name.toLowerCase().includes(en.toLowerCase())).length,
    }))
    .sort((a, b) => b.score - a.score);
  const [likes, setLikes] = useState(false);
  const [draft, edit] = useState(''),
    [query, setQuery] = useState(''),
    [popular, sort] = useState(false),
    [page, flip] = useState(0),
    [refresh, retry] = useState(0);
  const [items, update] = useState<Online[] | null>(null),
    [error, fail] = useState('');
  useEffect(() => {
    let canceled = false;
    update(null);
    fail('');
    if (likes) {
      update(
        favorites.filter((m) =>
          (m.name + ' ' + m.author + ' ' + cachedName(m.name))
            .toLowerCase()
            .includes((fighters[query] || query).toLowerCase()),
        ),
      );
      return;
    }
    run<Online[]>('search', { q: fighters[query] || query, home, popular, page, category, sort: order })
      .then((x) => {
        if (!canceled) update(x);
      })
      .catch((e) => {
        if (!canceled) fail(String(e));
      });
    return () => {
      canceled = true;
    };
  }, [query, popular, page, home, refresh, likes, favorites.length, order, category]);
  function search(q: string) {
    edit(q);
    setQuery(q.trim());
    flip(0);
  }
  return (
    <>
      {!home && (
        <>
          <div className="row">
            <h1>{uiText('发现模组')}</h1>
            {!likes && (
              <select
                aria-label={uiText('模组分类')}
                value={category}
                onChange={(e) => {
                  categorize(e.target.value);
                  flip(0);
                }}
              >
                {Object.entries({
                  '': '全部分类',
                  Characters: '角色',
                  'User Interface': '界面',
                  'Tools and Utilities': '工具',
                  Miscellaneous: '其他',
                  Stages: '舞台',
                  Audio: '音频',
                }).map(([id, name]) => (
                  <option value={id} key={id}>
                    {name}
                  </option>
                ))}
              </select>
            )}
            <form
              className="input"
              onSubmit={(e) => {
                e.preventDefault();
                search(draft);
              }}
            >
              <Search />
              <input
                aria-label={uiText('搜索模组')}
                placeholder={uiText('搜索角色或模组，按 Enter')}
                value={draft}
                onChange={(e) => edit(e.target.value)}
              />
              {draft && (
                <button className="icon" type="button" onClick={() => search('')}>
                  <X />
                </button>
              )}
            </form>
            <div className="segment">
              {['最新', '热门'].map((v, i) => (
                <button
                  key={i}
                  className={!order && !likes && +popular === i ? 'selected' : ''}
                  onClick={() => {
                    setLikes(false);
                    orderBy('');
                    sort(!!i);
                    flip(0);
                  }}
                >
                  {uiText(v)}
                </button>
              ))}
              <button
                className={likes ? 'selected' : ''}
                onClick={() => {
                  setLikes(true);
                  search('');
                }}
              >
                <Heart />
                {uiText('收藏 ')}
              </button>
            </div>
          </div>
          <div className="chips">
            {!likes && (
              <select
                aria-label={uiText('模组排序')}
                value={order || (popular ? 'downloads' : '')}
                onChange={(e) => {
                  orderBy(e.target.value);
                  sort(false);
                  flip(0);
                }}
              >
                <option value="">{uiText('新发布')}</option>
                <option value="updatedAt">{uiText('最近更新')}</option>
                <option value="downloads">{uiText('下载最多')}</option>
                <option value="endorsements">{uiText('点赞最多')}</option>
              </select>
            )}
            {history[0]?.score > 0 && !likes && (
              <button
                title={uiText('根据收藏与衣柜推荐 ' + history[0].cn)}
                onClick={() => {
                  categorize('');
                  orderBy('endorsements');
                  search(history[0].cn);
                }}
              >
                {uiText('推荐 · ')}
                {uiText(history[0].cn)}
              </button>
            )}
            {['全部', '春丽', '嘉米', '蛛俐', '不知火舞', '隆', '肯', '豪鬼', '特瑞'].map((s, i) => (
              <button
                key={s}
                className={query === (i ? s : '') ? 'active' : ''}
                onClick={() => search(i ? s : '')}
              >
                {uiText(s)}
              </button>
            ))}
            <LanguageSwitch />
            <button className="icon" title={uiText('刷新')} onClick={() => retry(refresh + 1)}>
              <RefreshCw />
            </button>
          </div>
        </>
      )}
      {error ? (
        <div className="empty">
          <span title={uiText(error)}>{uiText('暂时无法连接 Nexus Mods')}</span>
          <button onClick={() => retry(refresh + 1)}>{uiText('重试')}</button>
          <button onClick={web}>
            {uiText('打开官网 ')}
            <ExternalLink />
          </button>
        </div>
      ) : items?.length === 0 ? (
        <div className="empty">
          {uiText(likes && !query ? '还没有收藏的模组' : '没有找到模组')}
          {page === 0 && !likes && <button onClick={() => search('')}>{uiText('清除搜索')}</button>}
        </div>
      ) : (
        <div className="cards">
          {items
            ? items.map((m) => (
                <button className="card" key={m.modId} onClick={() => show(m)}>
                  <div className="photo">
                    <Cover url={m.thumbnailUrl || m.pictureUrl} />
                    {mods.some((x) => x.nexus === m.modId) && (
                      <em>
                        <Check />
                        {uiText('已导入 ')}
                      </em>
                    )}
                  </div>
                  <div className="caption">
                    <b title={m.name}>
                      <NexusText text={m.name} />
                    </b>
                    <small>
                      <span>{m.author}</span>
                      <Download />
                      {m.downloads.toLocaleString()}
                    </small>
                  </div>
                </button>
              ))
            : Array.from({ length: 4 }, (_, i) => <div className="skeleton" key={i} />)}
        </div>
      )}
      {!home && !error && !likes && (
        <div className="pages">
          <button
            disabled={!page}
            onClick={() => {
              flip(page - 1);
              document.querySelector('main')?.scrollTo(0, 0);
            }}
          >
            <ChevronLeft />
            {uiText('上一页 ')}
          </button>
          {page + 1}
          <button
            disabled={!items || items.length < 16}
            onClick={() => {
              flip(page + 1);
              document.querySelector('main')?.scrollTo(0, 0);
            }}
          >
            {uiText('下一页 ')}
            <ChevronRight />
          </button>
        </div>
      )}
    </>
  );
}

function ProgressBox({
  label,
  progress,
  destination,
}: {
  label: string;
  progress: Transfer | null;
  destination: string;
}) {
  const [canceling, setCancel] = useState(false);
  const { phase, name, done, total } = progress ?? { phase: label, name: '', done: 0, total: 0 };
  const percent = total ? Math.min(100, Math.floor((100 * done) / total)) : null;
  const canCancel = ['等待 N 网确认', '请求下载链接', '下载中'].includes(phase);
  return (
    <div role="status" className="meterbox">
      <div className="meterhead">
        <Download />
        <b>{uiText(canceling ? '正在取消' : phase)}</b>
        <strong>{percent !== null ? percent + '%' : done ? formatBytes(done) : '…'}</strong>
      </div>
      {name && (
        <div className="metername" title={uiText(name)}>
          {name}
        </div>
      )}
      <progress
        aria-label={uiText(phase)}
        max={total || 1}
        value={total ? Math.min(done, total) : undefined}
      />
      <div className="meterfoot">
        <span>
          {uiText(
            total
              ? formatBytes(done) + ' / ' + formatBytes(total)
              : phase === '等待 N 网确认'
                ? '请在 N 网窗口选择 Manual Download'
                : phase === '下载中'
                  ? '正在接收文件'
                  : '请稍候',
          )}
        </span>
        {canCancel && (
          <button
            disabled={canceling}
            className="link"
            onClick={() => {
              setCancel(true);
              run('cancel').catch(() => setCancel(false));
            }}
          >
            {uiText('取消下载 ')}
          </button>
        )}
      </div>
      {canCancel && (
        <small title={uiText(destination)}>
          <Folder />
          {destination}
        </small>
      )}
    </div>
  );
}
function SaveTo({ path, onPick }: { path: string; onPick: () => Promise<string> }) {
  const [target, set] = useState(path);
  return (
    <div className="saveto">
      <Folder />
      <span title={uiText(target)}>
        {uiText('保存到 ')}
        {target}
      </span>
      <button onClick={async () => set(await onPick())}>{uiText('更改')}</button>
    </div>
  );
}
function App() {
  const [ui, changeUI] = useState(currentLanguage);
  const [archives, listArchives] = useState<ArchiveItem[]>([]);
  const [studio, setStudio] = useState<{ ids: string[]; mix: boolean }>({ ids: [], mix: false });
  const [tab, nav] = useState(0),
    [state, setState] = useState<State>({
      game: '',
      valid: false,
      folder: '',
      destination: '',
      token: false,
      ready: false,
      owned: false,
      mods: [],
    });
  const [drag, drop] = useState(false),
    [busy, loading] = useState(''),
    [modal, dialog] = useState<Modal | null>(null),
    [toast, notify] = useState('');
  const [filter, find] = useState(''),
    [only, toggleOnly] = useState(false);
  const [progress, updateProgress] = useState<Transfer | null>(null);
  useEffect(() => {
    const sub = listen<Transfer>('ringkit-progress', ({ payload }) => {
      if (!locked.current || payload.task) return;
      updateProgress((old) => ({ ...payload, name: payload.name || old?.name || '' }));
    });
    return () => {
      sub.then((unlisten) => unlisten());
    };
  }, []);
  const locked = useRef(false),
    timer = useRef(0);
  const { mods, game, ready, owned, valid, folder, destination, token } = state,
    enabled = mods.filter((x) => x.on);
  const visible = mods.filter(
    (m) =>
      (!only || m.on) &&
      (m.name + ' ' + m.group + ' ' + m.author).toLowerCase().includes(filter.toLowerCase()),
  );
  const sync = async () => {
    const s = await run<State>('state');
    setState(s);
    return s;
  };
  const note = (s: string) => {
    notify(s);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => notify(''), 3400);
  };
  const account = useAccount(token, sync);
  const local = state.integration === 'local';
  const connected = !!state.integration && !local;
  const updates = useUpdates(connected ? mods : [], account.scope);
  const [newVersion, setVersion] = useState('');
  const [installed, installedUpdate] = useState(false);
  const [checking, setChecking] = useState(false);
  const [autoCheck, enableCheck] = useStored('ringkit.checkUpdates', true);
  async function checkApp(manual = false) {
    setChecking(true);
    try {
      const v = await run<string | null>('appCheck');
      setVersion(v || '');
      localStorage.setItem('ringkit.lastAppCheck', String(Date.now()));
      if (!v && manual) note('RingKit 已是最新版本');
    } catch (e) {
      if (manual) fail(e);
    } finally {
      setChecking(false);
    }
  }
  useEffect(() => {
    if (
      state.appUpdates &&
      autoCheck &&
      Date.now() - Number(localStorage.getItem('ringkit.lastAppCheck') || 0) > 86400000
    )
      void checkApp();
  }, [state.appUpdates, autoCheck]);
  function installUpdate() {
    if (queue.running || queue.count) {
      note('请先等待下载和安装结束，或取消任务');
      return;
    }
    dialog({
      title: '更新 RingKit 至 ' + newVersion + '？',
      body: '验证签名后替换当前程序，旧版会备份在同一目录。重新打开程序后生效。',
      action: '安装更新',
      go: () =>
        void job('更新程序', async () => {
          await run('appInstall', { version: newVersion });
          installedUpdate(true);
          note('更新已安装，请重新打开 RingKit');
        }),
    });
  }
  const [allFavorites, saveLikes] = useStored<Online[]>('ringkit.favorites', []);
  const favorites = allFavorites
    .filter((m) => !m.adultContent || (account.profile?.adult && m.ownerId === account.profile.id))
    .map((m) =>
      m.adultContent && account.profile?.blur ? { ...m, pictureUrl: '', thumbnailUrl: '' } : m,
    );
  const [auto, autoRepair] = useStored('ringkit.repair', true);
  const queue = useDownloads(state, sync, note);
  const fail = (e: unknown) => dialog({ title: '未能完成操作', body: String(e) });
  async function job(label: string, fn: () => Promise<void>) {
    if (locked.current) return;
    locked.current = true;
    updateProgress(null);
    loading(label);
    try {
      await fn();
    } catch (e) {
      if (String(e).includes('已取消下载') || String(e).includes('已关闭 N 网确认窗口'))
        note('下载已取消');
      else fail(e);
      await sync().catch(() => {});
    } finally {
      locked.current = false;
      loading('');
    }
  }
  function action(op: string, args: Args = {}, success = '') {
    void job('正在处理', async () => {
      await run(op, args);
      await sync();
      if (success) note(success);
    });
  }
  const web = (target: string, nexus = 0) => run('web', { target, nexus }).catch(fail);
  const go = (i: number) => {
    nav(i);
    document.querySelector('main')?.scrollTo(0, 0);
    if (i === 0) {
      toggleOnly(false);
      find('');
    }
  };
  useEffect(() => {
    sync()
      .then(async (s) => {
        if (s.valid && auto && (await run('maintenance'))) {
          await sync();
          dialog({
            title: '检测到游戏更新',
            body: '已检查缺失的部署文件。旧模组仍可能不兼容，建议先核对托管文件、检查更新，再离线测试。',
            action: '维护与恢复',
            go: () => go(8),
          });
        }
      })
      .catch(fail);
  }, []);
  useEffect(() => {
    const listener = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === 'enter') drop(!locked.current);
      if (p.type === 'leave' || p.type === 'drop') drop(false);
      if (p.type === 'drop' && !locked.current) {
        dialog(null);
        add('import', { paths: p.paths });
      }
    });
    return () => {
      listener.then((f) => f());
    };
  }, [ready, valid]);
  function configure(m?: Local) {
    dialog({
      title: '配置 REFramework',
      body: (
        <>
          <p>
            {uiText(
              '为加载资源模组，需要在游戏目录安装官方 dinput8.dll，并开启 Loose File Loader。已有的 DLL 不会被覆盖。 ',
            )}
          </p>
          <p>{uiText('第三方插件可能影响联机，建议离线使用。可在设置中移除本工具安装的加载器。')}</p>
          <button className="link" onClick={() => web('github')}>
            {uiText('查看组件来源 ')}
            <ExternalLink />
          </button>
        </>
      ),
      action: m ? '配置并启用' : '确认配置',
      go: () =>
        job('正在校验并配置加载器', async () => {
          await run('loader', { install: true });
          await sync();
          if (m) await switchMod(m);
          else note('已配置加载器');
        }),
    });
  }
  async function switchMod(m: Local, replace = false, overlay = false) {
    const result = await run<{ conflicts: string[] } | null>('toggle', { id: m.id, replace, overlay });
    if (result?.conflicts) {
      dialog({
        title: '切换冲突模组？',
        body: (
          <>
            <p>
              {uiText('切换到「')}
              {m.name}
              {uiText('」会关闭：')}
              {result.conflicts.join('、')}
            </p>
            <button onClick={() => openStudio([m.id])}>{uiText('逐个文件选择')}</button>
            <button
              onClick={() => {
                dialog(null);
                void job('正在按优先级启用', () => switchMod(m, false, true));
              }}
            >
              {uiText('保留两者，优先使用新模组（已指定的文件除外） ')}
            </button>
          </>
        ),
        action: '切换',
        go: () => job('正在切换', () => switchMod(m, true)),
      });
      return;
    }
    await sync();
    note(m.on ? '已关闭 ' + m.name : '已启用 ' + m.name);
  }
  function toggle(m: Local) {
    if (!m.on && m.requires?.length) {
      openStudio([m.id]);
      return;
    }

    if (!m.on && !valid) {
      go(2);
      note('请先选择街霸 6 目录');
      return;
    }
    if (!m.on && !ready && !isPak(m)) {
      configure(m);
      return;
    }
    if (!m.on && isPak(m)) {
      dialog({
        title: '启用 PAK 补丁？',
        body: '仅检查了包头，无法查看包内冲突。请确认来源可信且适配当前游戏版本。',
        action: '确认启用',
        go: () => void job('正在部署 PAK', () => switchMod(m)),
      });
      return;
    }
    void job(m.on ? '正在关闭模组' : '正在安装模组', () => switchMod(m));
  }
  async function finish(batch: Batch) {
    const s = await sync();
    if (batch.ids.length) go(0);
    if (batch.errors.length) {
      dialog({
        title: batch.ids.length ? '已导入 ' + batch.ids.length + ' 项，其余未导入' : '未导入模组',
        body: batch.errors.join('\n\n'),
      });
      return;
    }
    if (batch.ids.length > 1) {
      openStudio(batch.ids);
      return;
    }
    const m = s.mods.find((x) => x.id === batch.ids[0]);
    if (!m) return;
    if (!s.valid) {
      note('已导入，请先设置游戏目录');
      return;
    }
    dialog({
      title: '已导入模组',
      body: (
        <>
          <strong>{m.name}</strong>
          <p>
            {uiText(m.group)}　·　{formatBytes(m.size)}　·　{m.files.length}
            {uiText(' 个资源文件 ')}
          </p>
        </>
      ),
      action: '立即启用',
      go: () => toggle(m),
    });
  }
  function add(op: string, args: Args = {}) {
    void job('正在检查模组', async () => finish(await run<Batch>(op, args)));
  }
  const destinationRef = useRef(destination);
  destinationRef.current = destination;
  const destinationRow = () => (
    <SaveTo
      path={destination}
      onPick={async () => {
        try {
          await run('destination');
          return (await sync()).destination;
        } catch (e) {
          fail(e);
          return destination;
        }
      }}
    />
  );
  function enqueue(
    m: Pick<Online, 'name' | 'modId'>,
    op: 'portal' | 'browser' | 'download',
    file?: RemoteFile,
  ) {
    dialog(null);
    queue.enqueue({
      op,
      autoConfirm: account.enabled,
      nexus: m.modId,
      title: file?.label || m.name,
      slug: file?.slug,
      bytes: file?.bytes,
      kib: file?.kib,
      destination: destinationRef.current,
      file: file?.id,
      version: file?.version || undefined,
      name: file?.name,
    });
  }
  function choose(m: Pick<Online, 'name' | 'modId'>, external = false, automatic = false) {
    void job('正在读取文件列表', async () => {
      let reason = '';
      const [info, authorized] = await Promise.all([
        details(m.modId).catch(() => null),
        token
          ? run<RemoteFile[]>('files', { nexus: m.modId }).catch((e) => {
              reason = String(e);
              return [];
            })
          : Promise.resolve([]),
      ]);
      const files = options(info, authorized);
      const pick = preferred(files);
      if (automatic && !external && pick && (!reason || reason.includes('网页确认'))) {
        enqueue(m, pick.direct ? 'download' : 'portal', pick);
        return;
      }
      if (!files.length && !reason)
        reason = info
          ? '未找到可识别的当前版本，请到 N 网查看。'
          : '暂时无法读取文件列表，可在官网选择。';
      dialog({
        title: '选择下载文件',
        body: (
          <>
            {destinationRow()}
            <NexusFiles
              external={external}
              files={files}
              reason={reason}
              start={(op, f) => enqueue(m, op, f)}
            />
          </>
        ),
      });
    });
  }
  function remote(m: Online) {
    const liked = favorites.some((x) => x.modId === m.modId);
    const others = allFavorites.filter(
      (x) => x.modId !== m.modId || (x.adultContent && x.ownerId !== account.profile?.id),
    );
    let saved = liked;
    dialog({
      title: <NexusText text={m.name} />,
      body: (
        <>
          <Gallery online={m} mods={mods} open={(id) => web('details', id)} />
          <small>
            {m.author}　·　v{m.version}　·　{m.downloads.toLocaleString()}
            {uiText(' 次下载 ')}
          </small>
          <Summary
            m={m}
            saved={liked}
            toggle={() => {
              saved = !saved;
              saveLikes(
                saved
                  ? [m.adultContent ? { ...m, ownerId: account.profile?.id } : m, ...others]
                  : others,
              );
            }}
          />
          <button className="link" onClick={() => web('details', m.modId)}>
            {uiText('Nexus Mods 原页 ')}
            <ExternalLink />
          </button>
          {destinationRow()}

          {account.enabled && account.profile?.premium === false && (
            <p className="muted">
              {uiText('普通账号：如需官网确认，点一次 Slow Download 后自动安装。')}
            </p>
          )}
          {account.enabled && (
            <button className="link" onClick={() => choose(m)}>
              {uiText('手动选择文件 ')}
            </button>
          )}
          <button className="link" onClick={() => choose(m, true)}>
            {uiText('改用外部浏览器 ')}
            <ExternalLink />
          </button>
        </>
      ),
      action: token && !account.enabled ? '选择文件安装' : '下载并安装',
      go: () => choose(m, false, account.enabled),
    });
  }
  function edit(m: Local) {
    dialog({
      title: m.name,
      body: (
        <Metadata
          m={m}
          roles={Object.keys(fighters)}
          save={(args) => {
            dialog(null);
            action('edit', args, '已保存');
          }}
        />
      ),
    });
  }
  function setup() {
    dialog({
      title: 'Slots Loader',
      body: (
        <>
          <p>
            {uiText(
              state.slots
                ? '已检测到槽位组件。'
                : '退出游戏，解压组件包，打开 Slotsloader Manager，在设置里选择 Install dependencies。完成后重新检测。',
            )}
          </p>
          <p>
            {uiText(
              '第三方组件会修改游戏加载文件。仅限已拥有的服装，建议离线使用。游戏更新后请先按组件说明清理补丁。 ',
            )}
          </p>
          <button className="link" onClick={() => web('slots')}>
            {uiText('查看发布页 ')}
            <ExternalLink />
          </button>
          {!state.slots && (
            <button onClick={() => run('component').catch(fail)}>{uiText('打开组件包')}</button>
          )}
        </>
      ),
      action: '重新检测',
      go: () => void sync().catch(fail),
    });
  }
  function extra(m: Local) {
    if (!state.slots) {
      setup();
      return;
    }
    dialog({
      title: m.stage ? '新增舞台槽位' : '新增服装槽位',
      body:
        '将「' +
        m.name +
        '」交给 Slots Loader，下次启动游戏时生成独立槽位。' +
        (m.on ? '原位置的替换将撤销。' : ''),
      action: '添加',
      go: () => action('toggle', { id: m.id, extra: true }, '已添加到槽位目录'),
    });
  }
  function picture(m: Local) {
    const online = updates.index[m.nexus];
    return m.cover || online?.pictureUrl || online?.thumbnailUrl;
  }
  function preview(m: Local) {
    const online = updates.index[m.nexus];
    const src = m.cover || online?.thumbnailUrl || online?.pictureUrl;
    if (src) return <Cover url={src} fit={m.recipe} />;
    const role = m.group.split(/\s*[\/·]/)[0];
    const hue = Array.from(m.name).reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 360, 0);
    return (
      <div className="jersey" style={{ '--h': hue } as React.CSSProperties} aria-hidden>
        <strong>{(fighters[role] || role).toUpperCase()}</strong>
        <Shirt />
        <span>{uiText(m.group.match(/服装 (\d+)/)?.[1])}</span>
      </div>
    );
  }
  function openStudio(ids: string[] = [], mix = false) {
    dialog(null);
    setStudio({ ids, mix });
    go(7);
  }
  function gallery(m: Local) {
    const family = mods.filter((o) => m.pack && o.pack === m.pack);
    dialog({
      title: m.name,
      body: (
        <>
          <Gallery m={m} mods={mods} online={updates.index[m.nexus]} open={(n) => web('details', n)} />
          <p>{m.variant || m.origin}</p>
          <div className="actions">
            {family.length > 1 && (
              <button onClick={() => openStudio(family.map((o) => o.id))}>
                {uiText('同包选项 · ')}
                {family.length}
              </button>
            )}
            {!m.stage && !isPak(m) && (
              <>
                <button onClick={() => openStudio([m.id], true)}>{uiText('以此搭配')}</button>
                <button
                  onClick={() =>
                    dialog({
                      title: '编辑配色',
                      body: (
                        <>
                          <p>{m.name}</p>
                          <p>
                            {uiText(
                              '将服装导出为 ZIP，放入 ColorSync 编辑。保存完整服装 ZIP 后，拖回 RingKit 作为新模组导入。 ',
                            )}
                          </p>
                        </>
                      ),
                      action: '导出并打开 ColorSync',
                      go: () =>
                        job('导出服装', async () => {
                          if (await run('paletteZip', { id: m.id })) {
                            await web('palette');
                            note('已导出服装 ZIP');
                          }
                        }),
                    })
                  }
                >
                  {uiText('编辑配色 ')}
                  <ExternalLink />
                </button>
              </>
            )}
            {m.nexus > 0 && (
              <button onClick={() => web('details', m.nexus)}>{uiText('N 网原页')}</button>
            )}
          </div>
        </>
      ),
    });
  }
  function applyPlan(plan: Plan, launch = false) {
    if (!valid) {
      note('请先在设置中选择街霸 6 目录');
      return;
    }
    const picked = mods.filter((m) => plan.some((p) => p.id === m.id && !p.extra));
    const requireLoader = !ready && picked.some((m) => (!m.on || m.extra) && !isPak(m));
    const pak = picked.some((m) => !m.on && isPak(m));
    if (plan.some((p) => p.extra && !mods.find((m) => m.id === p.id)?.extra) && !state.slots) {
      setup();
      return;
    }
    const perform = () =>
      job('应用配置', async () => {
        if (requireLoader) await run('loader', { install: true });
        await run('apply', { plan });
        await sync();
        if (launch) await run('play');
        if (tab === 7) go(0);
        note('已应用配置');
      });
    if (requireLoader || pak)
      dialog({
        title: '确认部署？',
        body:
          (requireLoader ? '需要配置 REFramework 和散装资源加载器。' : '') +
          (pak ? '所选 PAK 仅检查包头，无法检查包内冲突。' : '') +
          ' 请确认来源可信，建议离线使用。',
        action: '确认应用',
        go: perform,
      });
    else void perform();
  }
  const incoming = useRef<() => Promise<void>>(async () => {});
  incoming.current = async () => {
    if (!state.destination || modal || locked.current || drag) return;
    const msg = await run<{
      plan: Plan;
      name: string;
      names: string[];
      ticket: string;
      nexus: number;
      file: number;
    } | null>('inbox');
    if (!msg) return;
    if (msg.plan) {
      dialog({
        title: '启动「' + msg.name + '」？',
        body: (
          <>
            <p>{uiText(msg.names.join(' · ') || '全部关闭')}</p>
            <p>{uiText('应用保存的配置并通过 Steam 启动街霸 6。第三方组件建议离线使用。')}</p>
          </>
        ),
        action: '应用并启动',
        go: () => applyPlan(msg.plan, true),
      });
    } else {
      const { nexus, file, ticket } = msg;
      if (!token) {
        dialog({
          title: '来自 N 网的下载请求',
          body: '请先连接 N 网账号，也可在「发现」中选择网页下载。',
          action: '连接账号',
          go: () => go(2),
        });
        return;
      }
      dialog({
        title: '接收 N 网下载？',
        body: (
          <>
            <p>
              {uiText('街霸 6 · 模组 #')}
              {nexus}
              {uiText(' · 文件 #')}
              {file}
            </p>
            <button onClick={() => web('details', nexus)}>
              {uiText('查看来源 ')}
              <ExternalLink />
            </button>
            {destinationRow()}
          </>
        ),
        action: '下载并安装',
        go: () =>
          job('核对文件', async () => {
            const files = await run<RemoteFile[]>('files', { nexus });
            const f = files.find((x) => x.id === file);
            if (!f) throw Error('此文件已下架或格式不支持，请到模组原页确认。');
            queue.enqueue({
              op: 'download',
              title: f.label || f.name,
              destination: destinationRef.current,
              nexus,
              file,
              ticket,
              name: f.name,
              version: f.version,
            });
            go(3);
          }),
      });
    }
  };
  useEffect(() => {
    let checking = false;
    const timer = window.setInterval(async () => {
      if (checking) return;
      checking = true;
      try {
        await incoming.current();
      } catch (e) {
        fail(e);
      } finally {
        checking = false;
      }
    }, 2200);
    return () => clearInterval(timer);
  }, []);
  function deleteMod(m: Local) {
    dialog({
      title: m.on ? '停用并删除模组？' : '删除模组？',
      body: (
        <>
          <b className="fileName">{m.name}</b>
          <p>{uiText('移入回收站后可以还原。保留下载的安装包。')}</p>
        </>
      ),
      action: m.on ? '停用并删除' : '移入回收站',
      destructive: true,
      go: () => action('trash', { id: m.id, deactivate: !!m.on }, '已移入回收站'),
    });
  }
  function purge(items: { id: string; name: string; size: number }[]) {
    const size = items.reduce((n, m) => n + m.size, 0);
    dialog({
      title: items.length === 1 ? '彻底删除模组？' : '清空回收站？',
      body: (
        <>
          <b className="fileName">
            {uiText(items.length === 1 ? items[0].name : items.length + ' 个模组')} · {formatBytes(size)}
          </b>
          <p>
            {uiText('删除后无法还原，引用这些模组的预设与快照也将无法直接使用。下载的安装包会保留。')}
          </p>
        </>
      ),
      action: '确认彻底删除',
      destructive: true,
      go: () => action('purge', { ids: items.map((m) => m.id) }, '已彻底删除'),
    });
  }
  function manageArchives() {
    void job('读取安装包', async () => {
      listArchives(await run<ArchiveItem[]>('archives'));
      go(9);
    });
  }
  function deleteArchive(item: ArchiveItem) {
    dialog({
      title: '彻底删除安装包？',
      body: (
        <>
          <b className="fileName">{item.name}</b>
          <p>{destination}</p>
          <p>
            {uiText('将从磁盘永久删除该文件（')}
            {formatBytes(item.size)}
            {uiText('），不影响已导入的模组。')}
          </p>
        </>
      ),
      action: '删除安装包',
      destructive: true,
      go: () =>
        job('删除安装包', async () => {
          listArchives(await run<ArchiveItem[]>('deleteArchive', { item, directory: destination }));
          note('安装包已删除');
        }),
    });
  }
  const offlinePanel = (
    <div className="empty localEdition">
      <p>{uiText('本地版支持拖入模组和管理衣柜。在线服务尚未启用。')}</p>
      <button onClick={() => web('listing')}>
        {uiText('打开 Nexus Mods')}
        <ExternalLink />
      </button>
    </div>
  );
  const binButton = (
    <button onClick={() => go(10)}>
      <Trash2 />
      {uiText('回收站 ')}
    </button>
  );
  const canRestoreMods = !!state.lastMods && !enabled.length;
  const switchToMods = canRestoreMods && !owned;
  function switchMode(modded: boolean) {
    if (!valid) {
      go(2);
      note('请先选择街霸 6 安装目录');
      return;
    }
    if (queue.running || queue.count) {
      note('请先等待下载和安装结束，或取消任务');
      return;
    }
    if (modded) {
      void job('正在恢复上次模组配置', async () => {
        const count = await run<number>('modded');
        const after = await sync();
        if (after.mods.filter((m) => m.on && !m.incomplete).length !== count)
          throw Error('模组状态与上次配置不一致，请在「维护与恢复」中检查部署。');
        go(0);
        note('已恢复上次配置，共启用 ' + count + ' 个模组');
      });
      return;
    }
    void job('正在恢复原版', async () => {
      const result = await run<{ disabled: number; loader: boolean; external: string[] }>('pure');
      const current = await sync();
      if (current.owned || current.mods.some((m) => m.on))
        throw Error('仍有部署未撤下，请在「维护与恢复」中检查。');
      if (result.disabled) go(0);
      if (result.external.length) {
        dialog({
          title: '仍有外部组件',
          body: 'RingKit 的部署已撤下。检测到 ' + result.external.join('、') + '，请用原安装工具移除。',
        });
      } else if (result.disabled)
        note(
          '已停用 ' +
            result.disabled +
            ' 个模组' +
            (result.loader ? '并移除加载器' : '') +
            '，已保存配置快照',
        );
      else note(result.loader ? '已移除 RingKit 安装的加载器' : '没有需要撤下的 RingKit 部署');
    });
  }
  const picker = (
    <>
      <button className="primary" onClick={() => add('pick')}>
        <Plus />
        {uiText('导入模组 ')}
      </button>
      <button onClick={() => add('pickDir')} title={uiText('导入文件夹')}>
        <FolderOpen />
        {uiText('文件夹 ')}
      </button>
    </>
  );
  return (
    <>
      <header>
        <div className="logo">
          <svg viewBox="0 0 60 36">
            <path d="M0 35L16 0H29L13 35ZM19 35L35 0H56L47 19H38L47 35H33L27 24L22 35Z" />
          </svg>
          RingKit
        </div>
        <nav>
          {[Layers3, Shirt, Compass, RefreshCw, Download, Settings2].map((Icon, k) => {
            const i = [0, 4, 1, 5, 3, 2][k];
            return (
              <button
                className={
                  i === (tab === 9 ? 3 : tab === 7 && studio.mix ? 4 : tab >= 6 ? 0 : tab)
                    ? 'current'
                    : ''
                }
                onClick={() => go(i)}
                key={i}
              >
                <Icon />
                {i === 2 && !!newVersion && !installed && <i className="newRelease" />}
                {uiText(['我的模组', '发现', '设置', '下载', '衣柜', '更新'][i])}
                {i === 5 && updates.count > 0 && (
                  <em aria-hidden className="queueCount">
                    {updates.count}
                  </em>
                )}
                {i === 3 && (queue.count || queue.attention.length) > 0 && (
                  <em className="queueCount">{queue.count || queue.attention.length}</em>
                )}
              </button>
            );
          })}
        </nav>
        <button
          className={'modeSwitch' + (switchToMods ? ' modded' : '')}
          title={uiText(
            switchToMods
              ? '恢复上次的 ' + state.lastMods + ' 个模组及其加载顺序、槽位和文件覆盖规则'
              : '撤下所有已启用模组和 RingKit 安装的加载器，保留模组库与下载包',
          )}
          onClick={() => switchMode(switchToMods)}
        >
          {switchToMods ? (
            <>
              <RotateCw />
              {uiText('一键恢复模组 ')}
            </>
          ) : (
            <>
              <RotateCcw />
              {uiText('一键恢复原版 ')}
            </>
          )}
        </button>
        <button
          className="play"
          onClick={() =>
            enabled.length || owned
              ? dialog({
                  title: '启动街霸 6？',
                  body: '游戏将加载第三方组件，建议离线使用。要撤下 RingKit 部署的模组和加载器，请取消后点击「一键恢复原版」。',
                  action: '继续启动',
                  go: () => action('play'),
                })
              : action('play')
          }
          disabled={!valid}
        >
          <Play fill="currentColor" />
          {uiText('启动游戏 ')}
        </button>
      </header>
      <main>
        <section>
          {tab === 7 && (
            <Studio
              key={JSON.stringify(studio)}
              mods={mods}
              initial={studio.ids}
              picture={picture}
              mix={studio.mix}
              preview={preview}
              show={gallery}
              back={() => go(studio.mix ? 4 : 0)}
              apply={applyPlan}
              remove={(ids) =>
                dialog({
                  title: '移入回收站？',
                  body: '移除所选的 ' + ids.length + ' 个未启用模组。',
                  action: '移入回收站',
                  destructive: true,
                  go: () => {
                    go(0);
                    action('removeMany', { ids }, '已移入回收站');
                  },
                })
              }
              save={(name, sources) =>
                void job('合成搭配', async () => {
                  const id = await run<string>('recipe', { name, sources });
                  const latest = await sync();
                  go(4);
                  const m = latest.mods.find((x) => x.id === id);
                  if (m)
                    dialog({
                      title: '已保存搭配',
                      body: (
                        <>
                          <p>
                            {m.name} · {uiText(m.group)}
                          </p>
                          <button onClick={() => extra(m)}>{uiText('添加为独立槽位')}</button>
                        </>
                      ),
                      action: '替换原服装',
                      go: () => toggle(m),
                    });
                })
              }
            />
          )}
          {(tab === 8 || tab === 10) && (
            <Recovery
              openTrash={tab === 10}
              purge={purge}
              mods={mods}
              action={action}
              back={() => go(0)}
              apply={applyPlan}
            />
          )}
          {tab === 4 && (
            <Wardrobe
              remove={deleteMod}
              mods={mods}
              edit={edit}
              toggle={toggle}
              extra={extra}
              setup={setup}
              find={() => go(1)}
              preview={preview}
              gallery={gallery}
              mix={(ids) => openStudio(ids, true)}
              tools={() =>
                dialog({
                  title: '游戏内扩展',
                  body: (
                    <>
                      <p>
                        {uiText(
                          'Slots Loader 管理额外服装和舞台。使用 Color Mod 在游戏内编辑颜色，或在 ColorSync 中编辑已有配色文件。 ',
                        )}
                      </p>
                      <div className="actions">
                        <button onClick={() => web('suite')}>
                          SF6 ModSuite <ExternalLink />
                        </button>
                        <button onClick={() => web('palette')}>
                          ColorSync <ExternalLink />
                        </button>
                      </div>
                    </>
                  ),
                })
              }
            />
          )}
          {tab === 5 && local && offlinePanel}
          {tab === 5 && connected && (
            <Updates
              mods={mods}
              updates={updates}
              show={remote}
              edit={edit}
              direct={token}
              upgrade={(list) => {
                for (const m of list) {
                  const f = updates.files[m.id];
                  queue.enqueue({
                    op: 'download',
                    autoConfirm: account.enabled,
                    title: m.name,
                    nexus: m.nexus,
                    upgrade: m.id,
                    destination,
                    file: f.fileId,
                    name: archive(f.uri) ? f.uri : '',
                    slug: f.sqid,
                    bytes: Number(f.sizeInBytes) || undefined,
                    kib: Number(f.size) || undefined,
                    version: f.version,
                  });
                }
                go(3);
              }}
            />
          )}
          {tab === 6 && <Profiles mods={mods} back={() => go(0)} apply={applyPlan} />}
          {tab === 0 && (
            <>
              <div className="row">
                <h1>{uiText('我的模组')}</h1>
                {!mods.length && (
                  <>
                    <div className="space" />
                    {binButton}
                  </>
                )}
                {!!mods.length && (
                  <>
                    <span className="muted">
                      {enabled.length} / {mods.length}
                      {uiText(' 已启用 ')}
                    </span>
                    <div className="space" />
                    <button onClick={() => go(6)}>
                      <Layers />
                      {uiText('预设与排序 ')}
                    </button>
                    {canRestoreMods && owned ? (
                      <button onClick={() => switchMode(true)}>
                        <RotateCw />
                        {uiText('恢复模组 ')}
                      </button>
                    ) : (
                      <button
                        disabled={!enabled.length}
                        onClick={() =>
                          dialog({
                            title: '关闭所有模组？',
                            body: '将移除本工具部署的资源，保留模组库和加载器。',
                            action: '全部关闭',
                            go: () => action('off', {}, '已关闭全部模组'),
                          })
                        }
                      >
                        <Power />
                        {uiText('全部关闭 ')}
                      </button>
                    )}
                    {picker}
                  </>
                )}
              </div>
              {!mods.length ? (
                <>
                  <div className="hero">
                    <div>
                      <h2>{uiText('将模组拖到这里')}</h2>
                      <p>{uiText('支持 ZIP、RAR、7Z、PAK 和含 natives 的文件夹')}</p>
                      <div className="actions">{picker}</div>
                    </div>
                    <Stick />
                  </div>
                  {connected && (
                    <>
                      {' '}
                      <div className="row sub">
                        <h2>{uiText('最新角色模组')}</h2>
                        <small>Nexus Mods</small>
                        <div className="space" />
                        <button className="link" onClick={() => go(1)}>
                          {uiText('查看全部 ')}
                          <ArrowRight />
                        </button>
                      </div>
                      <Market
                        key={account.scope}
                        home
                        show={remote}
                        mods={mods}
                        web={() => web('listing')}
                      />
                    </>
                  )}{' '}
                </>
              ) : (
                <>
                  <div className="row filters">
                    <button onClick={() => openStudio()}>{uiText('批量与冲突')}</button>
                    <button onClick={() => go(8)}>{uiText('维护与恢复')}</button>
                    {binButton}
                    <div className="input">
                      <Search />
                      <input
                        value={filter}
                        onChange={(e) => find(e.target.value)}
                        placeholder={uiText('搜索角色、模组或作者')}
                      />
                    </div>
                    <button className={only ? 'active' : ''} onClick={() => toggleOnly(!only)}>
                      <Check />
                      {uiText('仅已启用 ')}
                    </button>
                  </div>
                  {visible.map((m) => (
                    <article key={m.id}>
                      <button className="local" title={uiText('图片与选项')} onClick={() => gallery(m)}>
                        {preview(m)}
                      </button>
                      <div className="desc">
                        <b title={m.name}>{m.name}</b>
                        <small>
                          {uiText(m.extra ? '新增槽位 · ' : '')}
                          {uiText(m.group)}
                          {m.author ? '　·　' + m.author : ''}
                          {modVersion(m) ? '　·　v' + modVersion(m) : ''}　·　{formatBytes(m.size)}
                        </small>
                      </div>
                      {m.incomplete && (
                        <button className="warn" onClick={() => action('repair', {}, '已修复部署')}>
                          {uiText('修复 ')}
                        </button>
                      )}
                      {updates.status(m) === '可更新' && (
                        <button className="link" onClick={() => remote(updates.index[m.nexus])}>
                          {uiText('可更新 ')}
                        </button>
                      )}
                      <button className="icon" title={uiText('编辑分类与来源')} onClick={() => edit(m)}>
                        <Pencil />
                      </button>
                      <button
                        className="deleteAction"
                        title={uiText('删除模组')}
                        onClick={() => deleteMod(m)}
                      >
                        <Trash2 />
                        {uiText('删除 ')}
                      </button>
                      <button
                        className={'toggle ' + (m.on ? 'on' : '')}
                        role="switch"
                        aria-checked={m.on}
                        onClick={() => toggle(m)}
                      >
                        {uiText(m.on ? '已启用' : '已关闭')}
                        <i />
                      </button>
                    </article>
                  ))}
                  {!visible.length && <div className="empty">{uiText('没有符合条件的模组')}</div>}
                </>
              )}
            </>
          )}
          {tab === 1 && local && offlinePanel}
          {tab === 1 && connected && (
            <Market
              favorites={favorites}
              key={account.scope}
              home={false}
              show={remote}
              mods={mods}
              web={() => web('listing')}
            />
          )}
          {tab === 9 && (
            <>
              <div className="row">
                <button onClick={() => go(3)}>{uiText('返回下载')}</button>
                <h1>{uiText('N 网安装包')}</h1>
                <div className="space" />
                <button onClick={() => action('show', { which: 'destination' })}>
                  <FolderOpen />
                  {uiText('下载目录 ')}
                </button>
              </div>
              <small className="fileName">{destination}</small>
              {archives.map((item) => (
                <article key={item.name}>
                  <Archive />
                  <div className="desc">
                    <b className="fileName">{item.name}</b>
                    <small>
                      #{item.nexus} · {formatBytes(item.size)}
                    </small>
                  </div>
                  <button
                    className="deleteAction"
                    disabled={queue.count > 0}
                    title={uiText(queue.count ? '请等待下载任务结束' : '删除安装包')}
                    onClick={() => deleteArchive(item)}
                  >
                    <Trash2 />
                    {uiText('删除 ')}
                  </button>
                </article>
              ))}
              {!archives.length && (
                <div className="empty">{uiText('当前下载目录没有可识别的 N 网安装包')}</div>
              )}
            </>
          )}
          {tab === 3 && (
            <Downloads
              manageArchives={manageArchives}
              reselect={(modId, name) => choose({ modId, name })}
              queue={queue}
              openFolder={() => action('show', { which: 'destination' })}
              resolve={(ids) => {
                const m = mods.find((m) => ids.includes(m.id));
                if (!valid) {
                  go(2);
                  return;
                }
                if (ids.length === 1 && m && !m.on) {
                  toggle(m);
                  return;
                }
                go(0);
                if (ids.length > 1 && m) openStudio(ids);
              }}
            />
          )}
          {tab === 2 && (
            <>
              <div className="row">
                <h1>{uiText('设置')}</h1>
                <small>
                  RingKit {state.version}
                  {uiText(state.integration === 'testing' ? ' · 个人测试版' : local ? ' · 本地版' : '')}
                </small>
                <span className="space" />
                <div className="segment interfaceLang" role="group" aria-label={uiText('界面语言')}>
                  {(['zh', 'en'] as const).map((code) => (
                    <button
                      key={code}
                      aria-pressed={ui === code}
                      className={ui === code ? 'selected' : ''}
                      onClick={() => {
                        setLanguage(code);
                        changeUI(code);
                      }}
                    >
                      {code === 'zh' ? '简体中文' : 'English'}
                    </button>
                  ))}
                </div>
              </div>
              {connected && <Account account={account} testing={state.integration === 'testing'} />}
              {state.appUpdates && (
                <div className="option">
                  <RefreshCw />
                  <div>
                    <b>{uiText('自动检查程序更新')}</b>
                    {installed && <p>{uiText('重新打开 RingKit 后生效')}</p>}
                  </div>
                  <button
                    role="switch"
                    aria-label={uiText('自动检查程序更新')}
                    className={'toggle ' + (autoCheck ? 'on' : '')}
                    aria-checked={autoCheck}
                    onClick={() => enableCheck(!autoCheck)}
                  >
                    {uiText(autoCheck ? '已开启' : '已关闭')}
                    <i />
                  </button>
                  {!installed &&
                    (newVersion ? (
                      <button className="primary" onClick={installUpdate}>
                        {uiText('更新至 ')}
                        {newVersion}
                      </button>
                    ) : (
                      <button disabled={checking} onClick={() => void checkApp(true)}>
                        {uiText('检查程序更新')}
                      </button>
                    ))}
                </div>
              )}
              <div className="option">
                <Gamepad2 />
                <div>
                  <b>{uiText('街霸 6 安装目录')}</b>
                  <p>{uiText(game || '未找到游戏')}</p>
                </div>
                <button onClick={() => action('scan')}>
                  <RefreshCw />
                  {uiText('重新识别 ')}
                </button>
                <button onClick={() => action('game')}>{uiText('选择目录')}</button>
              </div>
              <div className="option">
                <ShieldCheck />
                <div>
                  <b>REFramework</b>
                  <p>{uiText(ready ? '已开启 Loose File Loader' : '启用资源模组时需要配置加载器')}</p>
                </div>
                {!ready && (
                  <button disabled={!valid} onClick={() => configure()}>
                    {uiText('配置加载器 ')}
                  </button>
                )}
                {owned && (
                  <button
                    disabled={!!enabled.length}
                    title={uiText('请先关闭所有模组')}
                    onClick={() =>
                      dialog({
                        title: '移除加载器？',
                        body: '将移除 RingKit 安装的 dinput8.dll，保留已导入的模组。',
                        action: '移除加载器',
                        destructive: true,
                        go: () => action('loader', { install: false }),
                      })
                    }
                  >
                    {uiText('移除加载器 ')}
                  </button>
                )}
              </div>
              <div className="option">
                <Folder />
                <div>
                  <b>{uiText('模组下载目录')}</b>
                  <p>{destination}</p>
                </div>
                <button onClick={() => action('show', { which: 'destination' })}>
                  {uiText('打开目录')}
                </button>
                <button onClick={() => action('destination')}>{uiText('更改')}</button>
              </div>
              <div className="option">
                <FolderOpen />
                <div>
                  <b>{uiText('外部浏览器下载目录')}</b>
                  <p>{folder}</p>
                </div>
                <button onClick={() => action('folder')}>{uiText('更改')}</button>
              </div>
              {connected && <LanguageSwitch settings />}
              {(connected || state.nxm) && (
                <div className="option">
                  <Download />
                  <div>
                    <b>{uiText('接收 NXM 下载')}</b>
                    <p>{uiText('仅处理街霸 6 链接，需要连接 N 网账号。')}</p>
                  </div>
                  <button
                    onClick={() =>
                      dialog({
                        title: state.nxm ? '取消 NXM 关联？' : '关联 NXM 链接？',
                        body: state.nxm
                          ? '只移除当前程序的关联。'
                          : '将注册为当前 Windows 用户的 NXM 处理程序，影响所有游戏的 NXM 链接。已有其他程序时不会覆盖。',
                        action: state.nxm ? '取消关联' : '确认关联',
                        go: () =>
                          action('nxm', { enable: !state.nxm }, state.nxm ? '已取消关联' : '已关联 NXM'),
                      })
                    }
                  >
                    {uiText(state.nxm ? '解除关联' : '关联 NXM')}
                  </button>
                </div>
              )}
              <div className="option">
                <Shirt />
                <div>
                  <b>{uiText('服装与舞台槽位')}</b>
                  <p>{uiText(state.slots ? '已检测到 Slots Loader' : '未检测到 Slots Loader')}</p>
                </div>
                <button onClick={setup}>{uiText('槽位组件')}</button>
              </div>
              <div className="option">
                <RefreshCw />
                <div>
                  <b>{uiText('游戏更新后自动修复')}</b>
                  <p>{uiText('启动工具时补回缺失的资源，不覆盖已改动的文件。')}</p>
                </div>
                <button
                  className={'toggle ' + (auto ? 'on' : '')}
                  role="switch"
                  aria-checked={auto}
                  onClick={() => autoRepair(!auto)}
                >
                  {uiText(auto ? '已开启' : '已关闭')}
                  <i />
                </button>
                <button
                  disabled={!valid || !enabled.length}
                  onClick={() => action('repair', {}, '已检查并补齐部署')}
                >
                  {uiText('立即修复 ')}
                </button>
              </div>
              <div className="option">
                <Layers />
                <div>
                  <b>{uiText('迁移与恢复')}</b>
                  <p>{uiText('导入 Fluffy 的 Mods 目录，原库保持不变。')}</p>
                </div>
                <button onClick={() => add('migrate')}>{uiText('导入 Fluffy')}</button>
                <button onClick={() => go(8)}>{uiText('维护与恢复')}</button>
              </div>
              <div className="option">
                <HardDrive />
                <div>
                  <b>{uiText('本地资料库')}</b>
                  <p>RingKit.data</p>
                </div>
                <button onClick={() => action('show')}>{uiText('打开文件夹')}</button>
              </div>
            </>
          )}
        </section>
      </main>
      {tab !== 3 && <MiniTransfer queue={queue} open={() => go(3)} />}
      <footer>
        <button className="link" onClick={() => (valid ? action('show', { which: 'game' }) : go(2))}>
          <i className={valid ? 'ok' : ''} />
          {uiText(valid ? '街霸 6' : '选择游戏目录')}
        </button>
        <span>{game}</span>
        <div className="space" />
        <button className="link" onClick={() => go(2)}>
          <Archive />
          {uiText(ready ? '加载器已就绪' : '加载器未配置')}
          <ChevronRight />
        </button>
      </footer>
      <Dialog.Root
        open={!!modal}
        onOpenChange={(v) => {
          if (!v) dialog(null);
        }}
      >
        <Dialog.Portal>
          <Dialog.Overlay className="shade" />
          <Dialog.Content className="dialog" aria-describedby={undefined}>
            <Language preview>
              <Dialog.Title>{uiText(modal?.title)}</Dialog.Title>
              <Dialog.Close className="icon close">
                <X />
              </Dialog.Close>
              <div className="body">{uiText(modal?.body)}</div>
              <div className="actions right">
                <Dialog.Close>{uiText(modal?.action ? '取消' : '关闭')}</Dialog.Close>
                {modal?.action && (
                  <button
                    className={modal.destructive ? 'dangerButton' : 'primary'}
                    onClick={() => {
                      dialog(null);
                      modal.go?.();
                    }}
                  >
                    {uiText(modal.action)}
                  </button>
                )}
              </div>
            </Language>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
      {toast && (
        <div role="status" className="toast">
          {uiText(toast)}
        </div>
      )}
      {busy && (
        <div className="blocking">
          {progress || busy.includes('下载') || busy.includes('N 网') ? (
            <ProgressBox label={busy} progress={progress} destination={destination} />
          ) : (
            <>
              <LoaderCircle className="spin" />
              {uiText(busy)}
            </>
          )}
        </div>
      )}
      {drag && (
        <div className="drag">
          <Upload />
          {uiText('松开以导入模组 ')}
        </div>
      )}
    </>
  );
}
createRoot(document.getElementById('root')!).render(
  <Language>
    <App />
  </Language>,
);
