import { uiText } from './i18n';
import { sameDownload, details, successor, type NextFile } from './nexus';
import { current, part, isPak, modVersion, type Plan } from './library';
import { useStored } from './useStored';
import { Description, LanguageSwitch, NexusText } from './translation';
import { useEffect, useRef, useState } from 'react';
import {
  FileDown,
  MonitorPlay,
  ArrowDown,
  ArrowUp,
  ArrowLeft,
  Check,
  Heart,
  Pencil,
  Plus,
  RefreshCw,
  Shirt,
  Trash2,
} from 'lucide-react';
import { run, type Local, type Online } from './bridge';

function compare(local: string, remote: string) {
  const clean = (v: string) =>
    v
      .trim()
      .toLowerCase()
      .replace(/^v\s*(?=\d)/, '');
  const a = clean(local),
    b = clean(remote);
  if (!a) return '待填写版本';
  if (!b) return '未标版本';
  if (a === b) return '已是最新';
  if (![a, b].every((s) => /^\d+([.-]\d+)*$/.test(s))) return '版本不同';
  const [x, y] = [a, b].map((s) => s.split(/[.-]/).map(Number));
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const delta = (y[i] || 0) - (x[i] || 0);
    if (delta) return delta > 0 ? '可更新' : '本地较新';
  }
  return '已是最新';
}
export function useUpdates(mods: Local[], scope: string) {
  const [files, setFiles] = useState<Record<string, NextFile>>({});
  const [index, setIndex] = useState<Record<number, Online>>({});
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(''),
    [last, setLast] = useState('');
  const ids = [...new Set(mods.map((m) => m.nexus).filter(Boolean))].sort((a, b) => a - b);
  const generation = useRef(0);
  async function check() {
    const id = ++generation.current;
    setError('');
    setBusy(true);
    const entries: Record<number, Online> = {};
    const matched: Record<string, NextFile> = {};
    try {
      for (let i = 0; i < ids.length; i += 10) {
        const batch = await run<Online[]>('updates', { ids: ids.slice(i, i + 10) });
        if (generation.current !== id) return;
        for (const m of batch) entries[m.modId] = m;
      }
      for (const nexus of ids) {
        if (generation.current !== id) return;
        const group = mods.filter((m) => m.nexus === nexus && m.origin);
        if (!group.length) continue;
        const data = await details(nexus, true).catch(() => null);
        if (data)
          for (const m of group) {
            const f = successor(m, data);
            if (f) matched[m.id] = f;
          }
      }
      if (generation.current === id)
        setLast(new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' }));
    } catch {
      if (generation.current === id) setError('部分版本获取失败，请重试');
    } finally {
      if (generation.current === id) {
        setFiles(matched);
        setIndex(entries);
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    setIndex({});
    setFiles({});
    void check();
  }, [
    scope,
    mods
      .filter((m) => m.nexus)
      .map((m) => m.id + ':' + m.nexus)
      .sort()
      .join(','),
  ]);
  function status(m: Local) {
    if (!m.nexus) return '关联 N 网';
    const remote = index[m.nexus];
    const f = files[m.id];
    if (
      f &&
      !sameDownload(m, f) &&
      mods.some((x) => x.id !== m.id && x.nexus === m.nexus && sameDownload(x, f))
    )
      return '新版已入库';
    return remote
      ? compare(modVersion(m), f?.version || remote.version || '')
      : busy
        ? '检查中'
        : '暂不可用';
  }
  const count = mods.filter((m) => status(m) === '可更新').length;
  return { count, busy, error, last, check, status, index, files };
}

function ChangeLog({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  const [limit, more] = useState(800);
  return (
    <details className="updateLog" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>{uiText('变更')}</summary>
      {open && (
        <div>
          <NexusText text={text.slice(0, limit)} detail />
          {limit < text.length && (
            <button className="link" onClick={() => more(limit + 800)}>
              {uiText('继续阅读')}
            </button>
          )}
        </div>
      )}
    </details>
  );
}
type Edit = (m: Local) => void;
export function Updates({
  mods,
  updates: u,
  upgrade,
  direct,
  show,
  edit,
}: {
  mods: Local[];
  updates: ReturnType<typeof useUpdates>;
  upgrade: (mods: Local[]) => void;
  direct: boolean;
  show: (m: Online) => void;
  edit: Edit;
}) {
  const [only, set] = useState(false);
  const entries = mods
    .filter((m) => !only || u.status(m) === '可更新')
    .sort((a, b) => Number(u.status(b) === '可更新') - Number(u.status(a) === '可更新'));
  const auto = entries.filter((m) => m.on && u.status(m) === '可更新' && u.files[m.id] && !isPak(m));
  const linked = mods.some((m) => m.nexus);
  return (
    <>
      <div className="row">
        <h1>{uiText('模组更新')}</h1>
        <div className="space" />
        {u.error ? (
          <span className="warn">{uiText(u.error)}</span>
        ) : (
          linked &&
          u.last && (
            <small>
              {uiText('上次检查')}
              {u.last}
            </small>
          )
        )}
        {direct && auto.length > 1 && (
          <button className="primary" onClick={() => upgrade(auto)}>
            {uiText('更新已启用 · ')}
            {auto.length}
          </button>
        )}
        <button disabled={!linked || u.busy} onClick={u.check}>
          <RefreshCw className={u.busy ? 'spin' : ''} />
          {uiText(u.busy ? '检查中' : '检查更新')}
        </button>
      </div>
      {!!mods.length && (
        <div className="segment fit">
          {['全部 ' + mods.length, '可更新 ' + u.count].map((s, i) => (
            <button key={i} className={i === +only ? 'selected' : ''} onClick={() => set(!!i)}>
              {uiText(s)}
            </button>
          ))}
        </div>
      )}
      {entries.map((m) => {
        const r = u.index[m.nexus],
          label = u.status(m);
        return (
          <article key={m.id}>
            <div className="desc">
              <b title={m.name}>{m.name}</b>
              <small>
                {m.nexus ? '#' + m.nexus + '　·　' : ''}
                {uiText(modVersion(m) || '本地版本未知')}
                {uiText(r ? '　→　' + (u.files[m.id]?.version || r.version || '未知') : '')}
              </small>
            </div>
            {u.files[m.id]?.changelogText && <ChangeLog text={u.files[m.id].changelogText!} />}
            {direct && m.on && label === '可更新' && u.files[m.id] && !isPak(m) && (
              <button onClick={() => upgrade([m])}>{uiText('一键更新')}</button>
            )}
            {m.nexus > 0 && (
              <button className="icon" title={uiText('编辑来源与版本')} onClick={() => edit(m)}>
                <Pencil />
              </button>
            )}
            <button
              className={label === '可更新' ? 'primary' : ''}
              onClick={() => (r && modVersion(m) ? show(r) : edit(m))}
            >
              {uiText(label)}
            </button>
          </article>
        );
      })}
      {!entries.length && (
        <div className="empty">
          {uiText(mods.length ? '暂无可用更新' : '导入模组后，在这里检查更新')}
        </div>
      )}
    </>
  );
}
export function Metadata({
  m,
  roles,
  save,
}: {
  m: Local;
  roles: string[];
  save: (fields: Record<string, unknown>) => void;
}) {
  const match = m.group.match(/^(.+?)(?:\s*\/\s*服装 (\d+))?$/);
  const [role, setRole] = useState(match?.[1] || '通用'),
    [slot, setSlot] = useState(match?.[2] || '');
  const [id, setId] = useState(String(m.nexus || '')),
    [v, setVersion] = useState(modVersion(m));
  const choices = [...new Set(['通用', '舞台', ...roles, role])];
  const [needs, requireText] = useState((m.requires || []).join('; ')),
    [exclusive, group] = useState(m.exclusive || '');
  return (
    <form
      className="fields"
      onSubmit={(e) => {
        e.preventDefault();
        save({
          id: m.id,
          stage: role === '舞台',
          ...(!m.on
            ? {
                requires: needs
                  .split(/[;；]/)
                  .map((s) => s.trim())
                  .filter(Boolean),
                exclusive: exclusive.trim(),
              }
            : {}),
          nexus: Number(id),
          version: v,
          group:
            role +
            (role !== '舞台' && Number(slot)
              ? '  /  服装 ' + String(Number(slot)).padStart(2, '0')
              : ''),
        });
      }}
    >
      <label>
        {uiText('衣柜分类 ')}
        <select value={role} onChange={(e) => setRole(e.target.value)}>
          {choices.map((c) => (
            <option key={c} value={c}>
              {uiText(c)}
            </option>
          ))}
        </select>
      </label>
      <label>
        {uiText('原服装槽 ')}
        <input
          placeholder={uiText('未分类')}
          type="number"
          min={1}
          max={99}
          value={slot}
          onChange={(e) => setSlot(e.target.value)}
        />
      </label>
      <label>
        {uiText('N 网模组编号 ')}
        <input
          placeholder={uiText('例如 616')}
          type="number"
          min={1}
          max={4294967295}
          value={id}
          onChange={(e) => setId(e.target.value)}
        />
      </label>
      <label>
        {uiText('本地版本 ')}
        <input
          placeholder={uiText('例如 1.2')}
          maxLength={80}
          value={v}
          onChange={(e) => setVersion(e.target.value)}
        />
      </label>
      <label>
        {uiText('前置模组（分号分隔） ')}
        <input
          value={needs}
          disabled={m.on}
          onChange={(e) => requireText(e.target.value)}
          placeholder={uiText('名称或 #编号')}
        />
      </label>
      <label>
        {uiText('互斥组 ')}
        <input
          value={exclusive}
          disabled={m.on}
          onChange={(e) => group(e.target.value)}
          placeholder={uiText('同名组只选一件')}
        />
      </label>
      <button className="primary">{uiText('保存')}</button>
    </form>
  );
}
export function Summary({ m, saved, toggle }: { m: Online; saved: boolean; toggle: () => void }) {
  const [liked, like] = useState(saved);
  return (
    <>
      {m.summary && (
        <p>
          <NexusText text={m.summary} detail />
        </p>
      )}
      <div className="actions">
        <button
          onClick={() => {
            toggle();
            like(!liked);
          }}
          className={liked ? 'active' : ''}
        >
          <Heart fill={liked ? 'currentColor' : 'none'} />
          {uiText(liked ? '已收藏' : '收藏')}
        </button>
        <LanguageSwitch preview />
      </div>
      <Description id={m.modId} />
    </>
  );
}
export function Wardrobe({
  mods,
  remove,
  edit,
  toggle,
  extra,
  find,
  setup,
  preview,
  gallery,
  mix,
  tools,
}: {
  gallery: Edit;
  remove: Edit;
  mix: (ids: string[]) => void;
  tools: () => void;
  mods: Local[];
  edit: Edit;
  toggle: Edit;
  extra: Edit;
  find: () => void;
  setup: () => void;
  preview: (m: Local) => React.ReactNode;
}) {
  const labels = (m: Local) => m.group.split(' · ').map((g) => g.split(/\s*\/\s*/));
  const roles = [...new Set(mods.flatMap((m) => labels(m).map((parts) => parts[0])))].sort((a, b) =>
    a === '通用' ? 1 : b === '通用' ? -1 : a.localeCompare(b, 'zh'),
  );
  const [query, search] = useState(''),
    [kind, filter] = useState('全部');
  const [chosen, set] = useState('');
  const role = roles.includes(chosen) ? chosen : roles[0];
  const outfits = (r: string) => mods.filter((m) => labels(m).some(([name]) => name === r));
  const groups = new Map<string, Local[]>();
  const filtered = outfits(role).filter(
    (m) =>
      [m.name, m.author, m.group, m.variant].join(' ').toLowerCase().includes(query.toLowerCase()) &&
      (kind === '全部' ||
        (kind === '独立槽位' && m.extra) ||
        (kind === '我的搭配' && m.recipe) ||
        m.files.some((f) => part(f) === kind)),
  );
  for (const m of filtered) {
    const slots = new Set(
      labels(m)
        .filter(([r]) => r === role)
        .map(([, s]) => (m.extra ? '新增槽位' : s || '其他')),
    );
    for (const s of slots) groups.set(s, [...(groups.get(s) || []), m]);
  }
  return (
    <>
      <div className="row">
        <h1>{uiText('角色衣柜')}</h1>
        <div className="space" />
        <button className="link" onClick={tools}>
          {uiText('配色与扩展 ')}
        </button>
        <button className="link" onClick={setup}>
          {uiText('槽位组件 ')}
        </button>
        <button
          className="primary"
          disabled={!filtered.some((m) => !m.stage && !isPak(m))}
          onClick={() => mix(filtered.filter((m) => m.on && !isPak(m) && !m.stage).map((m) => m.id))}
        >
          {uiText('自由搭配 ')}
        </button>
        <button onClick={find}>
          <Plus />
          {uiText('发现模组 ')}
        </button>
      </div>
      {!mods.length ? (
        <div className="empty">
          <Shirt />
          {uiText('还没有服装')}
          <button onClick={find}>{uiText('去发现')}</button>
        </div>
      ) : (
        <div className="closet">
          <div className="roster">
            {roles.map((r) => (
              <button key={r} className={role === r ? 'selected' : ''} onClick={() => set(r)}>
                {uiText(r)}
                <span>{outfits(r).length}</span>
              </button>
            ))}
          </div>
          <div>
            <div className="row closetFilters">
              <input
                placeholder={uiText('搜索服装、槽位或作者')}
                value={query}
                onChange={(e) => search(e.target.value)}
              />
              <select
                value={kind}
                aria-label={uiText('服装类型')}
                onChange={(e) => filter(e.target.value)}
              >
                {[
                  '全部',
                  '独立槽位',
                  '我的搭配',
                  '发型',
                  '下装',
                  '饰品',
                  '鞋袜',
                  '服装',
                  '配色',
                  '面部',
                  '身体',
                  '贴图',
                ].map((s) => (
                  <option key={s} value={s}>
                    {uiText(s)}
                  </option>
                ))}
              </select>
            </div>
            {!groups.size && <div className="empty">{uiText('没有符合条件的服装')}</div>}
            {[...groups]
              .sort(([a], [b]) => a.localeCompare(b, 'zh'))
              .map(([slot, items]) => (
                <div className="outfits" key={slot}>
                  <h2>
                    {uiText(role)}
                    <span>{uiText(slot)}</span>
                  </h2>
                  <div className="rails">
                    {items.map((m) => (
                      <div className={'outfit ' + (m.on ? 'wear' : '')} key={m.id}>
                        <button
                          className="photo"
                          title={uiText('图片与选项')}
                          onClick={() => gallery(m)}
                        >
                          {preview(m)}
                          {m.on && (
                            <em>
                              <Check />
                              {uiText(m.extra ? '新增槽位' : '已启用')}
                            </em>
                          )}
                        </button>
                        <div className="caption">
                          <b title={m.name}>{m.name}</b>
                          <div className="actions">
                            <button
                              className="icon"
                              title={uiText('编辑分类与来源')}
                              onClick={() => edit(m)}
                            >
                              <Pencil />
                            </button>
                            {!m.extra && !isPak(m) && (
                              <button
                                className="icon"
                                title={uiText(m.stage ? '新增舞台槽位' : '新增服装槽位')}
                                onClick={() => extra(m)}
                              >
                                <Plus />
                              </button>
                            )}
                            <button
                              className="icon deleteAction"
                              title={uiText('删除模组')}
                              aria-label={uiText('删除模组')}
                              onClick={() => remove(m)}
                            >
                              <Trash2 />
                            </button>
                            <div className="space" />
                            <button className={m.on ? '' : 'primary'} onClick={() => toggle(m)}>
                              {uiText(m.on ? '关闭' : m.stage ? '启用' : '穿上')}
                            </button>
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              ))}
          </div>
        </div>
      )}
    </>
  );
}
type Preset = { name: string; plan: Plan };
export function Profiles({
  mods,
  apply,
  back,
}: {
  mods: Local[];
  apply: (plan: Plan) => void;
  back: () => void;
}) {
  const [profiles, save] = useStored<Preset[]>('ringkit.profiles', []);
  const [name, set] = useState('');
  const [message, tell] = useState('');
  async function transfer(op: string, p?: Preset) {
    try {
      const result = await run<Preset | null>(op, p || {});
      if (!result) return;
      if (op === 'profileIn') {
        let name = result.name,
          i = 1;
        while (profiles.some((x) => x.name === name)) name = result.name.slice(0, 48) + ' (' + ++i + ')';
        save([...profiles, { name, plan: result.plan }]);
        tell('已导入「' + name + '」');
      } else tell(op === 'shortcut' ? '已创建桌面快捷方式，打开后确认应用并启动游戏' : '预设已导出');
    } catch (e) {
      tell(String(e));
    }
  }
  const items = mods.filter((m) => m.on).sort((a, b) => a.priority - b.priority);
  const plan = current(mods);
  function swap(i: number, j: number) {
    [plan[i], plan[j]] = [plan[j], plan[i]];
    apply(plan);
  }
  return (
    <>
      <div className="row">
        <button className="icon" title={uiText('返回')} onClick={back}>
          <ArrowLeft />
        </button>
        <h1>{uiText('配置预设')}</h1>
        <button onClick={() => transfer('profileIn')}>{uiText('导入')}</button>
        <div className="space" />
        <input
          placeholder={uiText('新预设名称')}
          maxLength={36}
          value={name}
          onChange={(e) => set(e.target.value)}
        />
        <button
          className="primary"
          disabled={!name.trim() || profiles.some((x) => x.name === name.trim())}
          onClick={() => {
            save([...profiles, { name: name.trim(), plan }]);
            set('');
          }}
        >
          {uiText('保存当前 ')}
        </button>
      </div>
      {message && <p role="status">{uiText(message)}</p>}
      {profiles.map((p) => (
        <article key={p.name}>
          <div className="desc">
            <b>{p.name}</b>
            <small>
              {p.plan.map((t) => mods.find((m) => m.id === t.id)?.name || '已移除').join(' · ') ||
                '全部关闭'}
            </small>
          </div>
          <button
            className="icon"
            title={uiText('创建桌面启动快捷方式')}
            onClick={() => transfer('shortcut', p)}
          >
            <MonitorPlay />
          </button>
          <button className="icon" title={uiText('导出预设')} onClick={() => transfer('profileOut', p)}>
            <FileDown />
          </button>
          <button
            className="icon"
            title={uiText('删除预设')}
            onClick={() => save(profiles.filter((x) => x !== p))}
          >
            <Trash2 />
          </button>
          <button
            disabled={JSON.stringify(plan) === JSON.stringify(p.plan)}
            onClick={() => apply(p.plan)}
          >
            {uiText('应用 ')}
          </button>
        </article>
      ))}
      <div className="row sub">
        <h2>{uiText('加载优先级')}</h2>
        <small>{uiText('同名资源优先使用上方模组')}</small>
      </div>
      {items.map((m, i) => (
        <article key={m.id}>
          <span className="num">{String(i + 1).padStart(2, '0')}</span>
          <div className="desc">
            <b>{m.name}</b>
            <small>{uiText(m.extra ? '新增槽位' : isPak(m) ? 'PAK' : m.group)}</small>
          </div>
          <button disabled={!i} title={uiText('上移')} onClick={() => swap(i, i - 1)}>
            <ArrowUp />
          </button>
          <button disabled={i === plan.length - 1} title={uiText('下移')} onClick={() => swap(i, i + 1)}>
            <ArrowDown />
          </button>
        </article>
      ))}
      {!items.length && <div className="empty">{uiText('没有已启用的模组')}</div>}
    </>
  );
}
