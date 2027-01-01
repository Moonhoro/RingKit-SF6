import { OutfitCanvas, type OutfitScene } from './OutfitCanvas';
import { uiText, currentLanguage } from './i18n';
import { useEffect, useState, useRef } from 'react';
import {
  ArrowLeft,
  Maximize2,
  LoaderCircle,
  X,
  Check,
  ChevronLeft,
  ChevronRight,
  History,
  Images,
  Search,
  Trash2,
} from 'lucide-react';
import { run, type Local, type Online } from './bridge';
import { current, part, isPak, type Plan } from './library';
import { details, type Info } from './nexus';
import { NexusText, cachedName } from './translation';
const label = (m: Local) => (m.variant && m.variant !== m.name ? m.name + ' · ' + m.variant : m.name);
const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
const match = (m: Local, s: string) => same(m.name, s) || (!!m.nexus && s === '#' + m.nexus);
// Keep filenames intact on disk. Shorten Nexus suffixes and common outfit terms in the picker.
function outfitLabel(m: Local) {
  const clean = m.name
    .replace(/ \d+ \S+ \d{4}-\d\d-\d\dT\d\d-\d\d(?:-\d\d)?Z [a-z0-9_-]{5,32}(?: \(\d+\))?$/i, '')
    .replace(/-\d+-v?\d+(?:[.-]\d+){0,4}-\d{10}$/i, '');
  const short =
    currentLanguage() === 'zh'
      ? cachedName(clean)
          .replace(/\bselect screen(?: suit| outfit)?\b/gi, '选人画面')
          .replace(/\bgym\b/gi, '健身服')
          .replace(/\b(?:over\s+)?c0?(\d+)\b/gi, '· 服装 $1')
          .replace(/\bmai\b/gi, '不知火舞')
          .replace(/\bbarefoot\b/gi, '赤脚版')
          .replace(/\boutfit\b/gi, '服装')
      : clean;
  return m.variant && m.variant !== m.name ? short + ' · ' + m.variant : short;
}
// Group actual loose files only. A single mesh cannot be split into garments.
function outfitPart(path: string) {
  const name = path.split('\\').at(-1)!.toLowerCase();
  if (/\.tex(?:\.|$)/.test(name) && /_body_|skin/.test(name)) return '皮肤细节';
  if (/(?:_cmd_|color|palette|dye)/.test(name)) return '服装配色';
  const named = part(name);
  if (['发型', '鞋袜', '饰品', '面部', '下装'].includes(named)) return named;
  if (/\.(?:mesh|mdf2|havokcloth|chain2?)(?:\.|$)/.test(name)) return '整套造型';
  if (/\.tex(?:\.|$)/.test(name)) return '服装图案';
  return '其他';
}
const partOrder = [
  '整套造型',
  '服装图案',
  '服装配色',
  '发型',
  '面部',
  '下装',
  '鞋袜',
  '饰品',
  '皮肤细节',
  '其他',
];
function outfitConflict(paths: string[]) {
  const fighters = new Set<string>(),
    slots = new Set<string>();
  for (const p of paths) {
    const m = p.match(/\\esf(\d{3})[\\_](\d{3})(?:[\\_.]|$)/i);
    if (!m) continue;
    fighters.add(m[1]);
    if (m[2] !== '000' || /\.mesh\./i.test(p)) slots.add(m[2]);
  }
  if (fighters.size > 1) return '请选择同一个角色的服装';
  if (slots.size > 1) return '请选择相同服装编号，例如都选服装 01';
  return '';
}
type OutfitProps = {
  maps: [string, string][];
  items: [string, string][];
  pictures: { id: string; name: string; src: string }[];
};
function OutfitPreview({ items, pictures, maps }: OutfitProps) {
  const [scene, loadScene] = useState<OutfitScene | null>();
  const sceneRequest = JSON.stringify({ items, maps });
  useEffect(() => {
    if (!items.length) return;
    let live = true;
    const timer = setTimeout(() => {
      run<OutfitScene>('outfitScene', JSON.parse(sceneRequest))
        .then((value) => {
          if (live) loadScene(value || null);
        })
        .catch(() => {
          if (live) loadScene(null);
        });
    }, 90);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [sceneRequest]);
  const modal = useRef<HTMLDialogElement>(null);
  const [angle, turn] = useState(0);
  const [reference, setReference] = useState(false);
  const [source, select] = useState('');
  const [failed, ignore] = useState<string[]>([]);
  const [views, setViews] = useState<Record<number, string>>({});
  const [unavailable, fail] = useState(false);
  const available = pictures.filter((p) => !failed.includes(p.id));
  const current = Math.max(
    0,
    available.findIndex((p) => p.id === source),
  );
  const photo = available[current];
  const model = items.length > 0 && !unavailable;
  const usePhoto = !!photo && (!model || reference);
  const image = usePhoto ? photo.src : views[angle];
  const request = JSON.stringify(items);
  useEffect(() => {
    if (!model || usePhoto || image || scene !== null) return;
    let active = true;
    const timer = setTimeout(() => {
      run<string>('meshPreview', { items: JSON.parse(request), angle })
        .then((url) => {
          if (active) setViews((old) => ({ ...old, [angle]: url }));
        })
        .catch(() => {
          if (active) fail(true);
        });
    }, 80);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [request, angle, model, usePhoto, image, scene]);
  const move = (delta: number) => {
    if (usePhoto) select(available[(current + delta + available.length) % available.length].id);
    else turn((a) => (a + delta + 8) % 8);
  };
  const label = usePhoto
    ? uiText('来源参考图')
    : model
      ? uiText(
          scene === undefined ? '正在加载…' : scene?.maps.length ? '基础贴图预览' : '模型预览 · 无贴图',
        )
      : uiText('搭配预览');
  const stepper = usePhoto ? available.length > 1 : model;
  const panel = (large: boolean) => (
    <div className="fitStage">
      <div className="fitBar">
        <span>{label}</span>
        {model && photo && (
          <button className="link" onClick={() => setReference(!usePhoto)}>
            {uiText(usePhoto ? '看模型' : '看原图')}
          </button>
        )}
        <div className="space" />
        {large ? (
          <button className="icon" title={uiText('关闭')} onClick={() => modal.current?.close()}>
            <X />
          </button>
        ) : (
          (image || scene) && (
            <button className="icon" title={uiText('放大预览')} onClick={() => openFull()}>
              <Maximize2 />
            </button>
          )
        )}
      </div>
      {!usePhoto && scene ? (
        <OutfitCanvas
          scene={scene}
          angle={angle}
          large={large}
          expand={openFull}
          fallback={() => loadScene(null)}
        />
      ) : image ? (
        <img
          src={image}
          className={usePhoto ? 'fitPhoto' : 'fitShape'}
          alt={label}
          draggable={false}
          onClick={() => {
            if (!large) openFull();
          }}
          onError={() => (usePhoto ? ignore((old) => [...old, photo.id]) : fail(true))}
        />
      ) : (
        <div className="fitBlank">
          {model ? (
            <LoaderCircle className="spin" />
          ) : (
            <>
              <Images />
              {uiText(unavailable ? '暂不支持此模型' : '没有模型或参考图')}
            </>
          )}
        </div>
      )}
      {stepper && (
        <>
          <button
            className="fitPrev"
            title={uiText(usePhoto ? '上一张' : '向左旋转')}
            onClick={() => move(-1)}
          >
            <ChevronLeft />
          </button>
          <button
            className="fitNext"
            title={uiText(usePhoto ? '下一张' : '向右旋转')}
            onClick={() => move(1)}
          >
            <ChevronRight />
          </button>
        </>
      )}
      {usePhoto && (
        <span className="fitSource" title={photo.name}>
          {photo.name}
        </span>
      )}
    </div>
  );
  const [expanded, expand] = useState(false);
  function openFull() {
    expand(true);
  }
  useEffect(() => {
    if (expanded) modal.current?.showModal();
  }, [expanded]);
  return (
    <div
      className="fitPreview"
      onKeyDown={(e) => {
        if (stepper && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
          e.preventDefault();
          move(e.key === 'ArrowLeft' ? -1 : 1);
        }
      }}
    >
      {panel(false)}
      <dialog
        ref={modal}
        aria-label={label}
        onClose={() => expand(false)}
        onClick={(e) => {
          if (e.target === modal.current) modal.current.close();
        }}
      >
        {expanded && panel(true)}
      </dialog>
    </div>
  );
}

type Props = {
  picture: (m: Local) => string;
  mods: Local[];
  initial: string[];
  mix: boolean;
  back: () => void;
  apply: (p: Plan) => void;
  save: (name: string, sources: Record<string, string[]>) => void;
  remove: (ids: string[]) => void;
  preview: (m: Local) => React.ReactNode;
  show: (m: Local) => void;
};
export function Studio({
  mods,
  initial,
  mix,
  back,
  apply,
  save,
  remove,
  preview,
  show,
  picture,
}: Props) {
  const [advanced, setAdvanced] = useState(false);
  const base = current(mods);
  const catalog = mix ? mods.filter((m) => !m.stage && !isPak(m)) : mods;
  const options = !mix && initial.length > 1;
  const [onlyPack, restrict] = useState(options);
  const [ids, pick] = useState<string[]>(() => [
    ...new Set([
      ...(options ? [] : initial.filter((id) => catalog.some((m) => m.id === id))),
      ...(!mix ? base.map((x) => x.id) : []),
    ]),
  ]);
  const [q, search] = useState(''),
    [name, title] = useState(''),
    [focus, filter] = useState('全部'),
    [file, find] = useState(''),
    [limit, more] = useState(80);
  const [choices, choose] = useState<Record<string, string>>(() =>
    Object.fromEntries(base.flatMap((m) => m.pins?.map((f) => [f.toLowerCase(), m.id]) || [])),
  );
  const [marked, mark] = useState<string[]>([]);
  const [extras, setExtra] = useState<string[]>(() =>
    mix ? [] : base.filter((x) => x.extra).map((x) => x.id),
  );
  const chosen = ids.map((id) => catalog.find((m) => m.id === id)).filter((m): m is Local => !!m);
  const missing = chosen.flatMap((m) =>
    (m.requires || [])
      .filter((s) => !chosen.some((o) => o !== m && match(o, s)))
      .map((s) => ({ m, s, options: catalog.filter((o) => o !== m && match(o, s)) })),
  );
  const invalid = chosen.filter((m) =>
    chosen.some(
      (o) =>
        o !== m &&
        ((m.exclusive && same(m.exclusive, o.exclusive || '')) ||
          m.incompatible?.some((x) => match(o, x))),
    ),
  );
  const groups = new Map<
    string,
    { path: string; choices: Local[]; paths: Map<string, string>; kind: string }
  >();
  for (const m of chosen) {
    if (extras.includes(m.id) || isPak(m)) continue;
    for (const f of m.files) {
      const k = f.toLowerCase();
      if (!groups.has(k)) groups.set(k, { path: f, choices: [], paths: new Map(), kind: part(f) });
      groups.get(k)!.choices.push(m);
      groups.get(k)!.paths.set(m.id, f);
    }
  }
  // Keep companion physics/materials with the winning outfit when two meshes
  // replace the same file. Independent mesh files must remain selectable.
  const displaced = new Set<string>();
  if (mix)
    for (const { path, choices: owners } of groups.values()) {
      if (outfitPart(path) === '整套造型' && /\.mesh\./i.test(path) && owners.length > 1)
        for (const m of owners.slice(1)) displaced.add(m.id);
    }
  const rules = [...groups].map(([k, x]) => ({
    ...x,
    k,
    winner:
      mix && choices[k] === '-'
        ? undefined
        : x.choices.find((m) => m.id === choices[k]) ||
          (displaced.size && outfitPart(x.path) === '整套造型' && !/\.mesh\./i.test(x.path)
            ? x.choices.find((m) => !displaced.has(m.id))
            : x.choices[0]),
  }));
  const models: [string, string][] = [];
  const maps: [string, string][] = [];
  const byPart = new Map<string, typeof rules>();
  const clash = mix ? outfitConflict(rules.filter((r) => r.winner).map((r) => r.path)) : '';
  const used = new Set<string>();
  if (mix)
    for (const r of rules) {
      const kind = outfitPart(r.path);
      if (!byPart.has(kind)) byPart.set(kind, []);
      byPart.get(kind)!.push(r);
      if (!r.winner) continue;
      if (/_albd\.tex\./i.test(r.path)) maps.push([r.winner.id, r.paths.get(r.winner.id)!]);
      used.add(r.winner.id);
      if (/\.mesh(?:\.|$)/i.test(r.path.split('\\').at(-1)!))
        models.push([r.winner.id, r.paths.get(r.winner.id)!]);
    }
  const pictures = mix
    ? chosen
        .filter((m) => used.has(m.id) && picture(m))
        .map((m) => ({ id: m.id, name: label(m), src: picture(m) }))
    : [];
  const visible = rules.filter(
    (r) =>
      (mix || r.choices.length > 1) &&
      (focus === '全部' || focus === r.kind) &&
      r.path.toLowerCase().includes(file.toLowerCase()),
  );
  const types = [...new Set(rules.filter((r) => mix || r.choices.length > 1).map((r) => r.kind))];
  const entries = catalog
    .filter((m) => !onlyPack || initial.includes(m.id))
    .filter((m) =>
      [m.name, m.group, m.author, m.variant, m.origin]
        .join(' ')
        .toLowerCase()
        .includes(q.trim().toLowerCase()),
    )
    .sort((a, b) => +initial.includes(b.id) - +initial.includes(a.id));
  function check(m: Local) {
    if (ids.includes(m.id)) {
      if (mix && ids.length === 1) choose({});
      pick(ids.filter((id) => id !== m.id));
      return;
    }
    pick([
      m.id,
      ...ids.filter(
        (id) => !m.exclusive || !same(m.exclusive, catalog.find((x) => x.id === id)?.exclusive || ''),
      ),
    ]);
  }
  function fill(id: string) {
    const updates = Object.fromEntries(
      visible
        .filter((r) => id === '-' || !id || r.choices.some((m) => m.id === id))
        .map((r) => [r.k, id]),
    );
    choose({ ...choices, ...updates });
  }
  function commit() {
    if (mix) {
      const sources: Record<string, string[]> = {};
      for (const r of rules) if (r.winner) (sources[r.winner.id] ??= []).push(r.paths.get(r.winner.id)!);
      save(name.trim(), sources);
    } else {
      apply(
        chosen.map((m) => ({
          id: m.id,
          extra: extras.includes(m.id),
          pins: rules.filter((r) => choices[r.k] === m.id && r.winner === m).map((r) => r.k),
        })),
      );
    }
  }
  const disabled =
    !!clash ||
    !!marked.length ||
    (options && onlyPack && !chosen.some((m) => initial.includes(m.id))) ||
    !!missing.length ||
    !!invalid.length ||
    (mix && (!name.trim() || !rules.some((r) => r.winner)));
  return (
    <>
      <div className="row">
        <button className="icon" title={uiText('返回')} onClick={back}>
          <ArrowLeft />
        </button>
        <h1>{uiText(mix ? '自由搭配' : '批量与冲突')}</h1>
        <div className="space" />
        {mix && (
          <input
            placeholder={uiText('搭配名称')}
            maxLength={64}
            value={name}
            onChange={(e) => title(e.target.value)}
          />
        )}
        <button className="primary" disabled={disabled} onClick={commit}>
          <Check />
          {uiText(mix ? '保存到衣柜' : '应用选择')} · {chosen.length}
        </button>
      </div>
      <div className="workbench">
        <div className="ingredients">
          {mix && used.size > 0 && (
            <OutfitPreview
              key={JSON.stringify([models, maps])}
              items={models}
              maps={maps}
              pictures={pictures}
            />
          )}
          <div className="ingredientList">
            {options && (
              <div className="segment fit">
                <button className={onlyPack ? 'selected' : ''} onClick={() => restrict(true)}>
                  {uiText('本组选项 · ')}
                  {initial.length}
                </button>
                <button className={!onlyPack ? 'selected' : ''} onClick={() => restrict(false)}>
                  {uiText('全部模组 ')}
                </button>
              </div>
            )}
            <div className="input">
              <Search />
              <input
                placeholder={uiText('搜索模组、角色、选项')}
                value={q}
                onChange={(e) => search(e.target.value)}
              />
            </div>
            <div className="row">
              <button
                className="link"
                disabled={!!marked.length}
                onClick={() => pick([...new Set([...entries.map((m) => m.id), ...ids])])}
              >
                {uiText('全选 ')}
              </button>
              <button
                className="link"
                disabled={!!marked.length}
                onClick={() => {
                  const next = ids.filter((id) => !entries.some((m) => m.id === id));
                  if (mix && !next.length) choose({});
                  pick(next);
                }}
              >
                {uiText('清空选择 ')}
              </button>
              {!mix && (
                <button
                  className="link"
                  disabled={!marked.length && !entries.some((m) => !m.on)}
                  onClick={() =>
                    mark(marked.length ? [] : entries.filter((m) => !m.on).map((m) => m.id))
                  }
                >
                  {uiText(marked.length ? '取消删除' : '批量删除')}
                </button>
              )}
            </div>
            {marked.length > 0 && (
              <button className="warn" onClick={() => remove(marked)}>
                <Trash2 />
                {uiText('移入回收站 · ')}
                {marked.length}
              </button>
            )}
            {entries.map((m) => {
              const checked = marked.length ? marked.includes(m.id) : ids.includes(m.id);
              return (
                <div className={'ingredient ' + (checked ? 'picked' : '')} key={m.id}>
                  <button className="thumb" onClick={() => show(m)}>
                    {preview(m)}
                  </button>
                  <label>
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={!!marked.length && m.on}
                      onChange={() =>
                        marked.length
                          ? mark(checked ? marked.filter((x) => x !== m.id) : [...marked, m.id])
                          : check(m)
                      }
                    />
                    <div className="desc">
                      <b title={label(m)}>{mix ? outfitLabel(m) : label(m)}</b>
                      <small>
                        {uiText(
                          m.exclusive ||
                            (mix
                              ? m.group.replace(/^([^·/]+?)\s*\/\s*(服装 \d+)\s*·\s*\1\s*$/, '$1 / $2')
                              : m.group),
                        )}
                        {uiText(m.extra ? ' · 独立槽' : '')}
                        {uiText(m.requires?.length ? ' · 需 ' + m.requires.join('、') : '')}
                      </small>
                    </div>
                  </label>
                  {!mix && !isPak(m) && checked && !marked.length && (
                    <button
                      title={uiText(extras.includes(m.id) ? '改为普通替换' : '改为独立槽位')}
                      className={extras.includes(m.id) ? 'active' : ''}
                      onClick={() =>
                        setExtra(
                          extras.includes(m.id) ? extras.filter((id) => id !== m.id) : [...extras, m.id],
                        )
                      }
                    >
                      {uiText(extras.includes(m.id) ? '独立' : '替换')}
                    </button>
                  )}
                </div>
              );
            })}
            {!entries.length && <p className="empty">{uiText('没有符合条件的资源')}</p>}
          </div>
        </div>
        <div className="resources">
          {missing.map(({ m, s, options }, i) => (
            <div key={i} className="issue">
              <span>
                「{m.name}
                {uiText('」缺少前置：')}
                {uiText(s)}
              </span>
              {options.length === 1 && (
                <button onClick={() => check(options[0])}>{uiText('加入前置')}</button>
              )}
            </div>
          ))}
          {!!invalid.length && (
            <div className="issue">
              {uiText('选项互斥：')}
              {invalid.map((m) => m.name).join('、')}
            </div>
          )}
          {chosen.some(isPak) && (
            <div className="issue">{uiText('PAK 仅检查包头，包内冲突不可见。')}</div>
          )}
          {mix && (
            <div className="row mixMode">
              <div className="segment">
                <button className={!advanced ? 'selected' : ''} onClick={() => setAdvanced(false)}>
                  {uiText('按部件搭配')}
                </button>
                <button className={advanced ? 'selected' : ''} onClick={() => setAdvanced(true)}>
                  {uiText('高级文件')}
                </button>
              </div>
              <div className="space" />
              <button
                className="link"
                disabled={!chosen.length}
                onClick={() => {
                  choose({});
                  filter('全部');
                  find('');
                }}
              >
                {uiText('恢复默认')}
              </button>
            </div>
          )}
          {clash && <div className="issue">{uiText(clash)}</div>}
          {mix && !advanced ? (
            <>
              {!chosen.length ? (
                <div className="empty">{uiText('先在左侧勾选一套服装')}</div>
              ) : (
                <>
                  <div className="mixHeading">
                    <h2>{uiText('选用哪套服装的部件？')}</h2>
                    {chosen.length === 1 && (
                      <p>{uiText('左侧再勾选一套同角色、同编号的服装，就能切换来源。')}</p>
                    )}
                  </div>
                  {partOrder.map((kind) => {
                    const rows = byPart.get(kind);
                    if (!rows?.length) return null;
                    const candidates = chosen.filter((m) => rows.some((r) => r.paths.has(m.id)));
                    const selected = rows.every((r) => !r.winner)
                      ? '-'
                      : candidates.find((m) =>
                          rows.every((r) => r.winner?.id === (r.paths.has(m.id) ? m.id : undefined)),
                        )?.id || '';
                    return (
                      <div className="mixPart" key={kind}>
                        <div className="partName">{uiText(kind)}</div>
                        <select
                          aria-label={uiText(kind)}
                          value={selected}
                          onChange={(e) => {
                            const id = e.target.value;
                            choose({
                              ...choices,
                              ...Object.fromEntries(rows.map((r) => [r.k, r.paths.has(id) ? id : '-'])),
                            });
                          }}
                        >
                          {!selected && (
                            <option value="" disabled>
                              {uiText('多个来源')}
                            </option>
                          )}
                          {candidates.map((m) => (
                            <option key={m.id} value={m.id}>
                              {outfitLabel(m)}
                            </option>
                          ))}
                          <option value="-">{uiText('不使用')}</option>
                        </select>
                      </div>
                    );
                  })}
                  {models.length === 1 && byPart.has('整套造型') && (
                    <p className="mixHint">{uiText('这套服装只有一个模型，不能单独更换上衣或裤子。')}</p>
                  )}
                </>
              )}
            </>
          ) : (
            <>
              <div className="row">
                <h2>{uiText(mix ? '选择资源' : '同名文件')}</h2>
                <small>
                  {visible.length}
                  {uiText(' 项')}
                </small>
                <div className="space" />
                <select
                  value=""
                  aria-label={uiText('批量指定来源')}
                  onChange={(e) => fill(e.target.value)}
                >
                  <option disabled value="">
                    {uiText('批量指定来源 ')}
                  </option>
                  {mix && <option value="-">{uiText('不使用筛选结果')}</option>}
                  {chosen.map((m) => (
                    <option key={m.id} value={m.id}>
                      {label(m)}
                    </option>
                  ))}
                </select>
              </div>
              <div className="row">
                <select
                  aria-label={uiText('部件')}
                  value={focus}
                  onChange={(e) => {
                    filter(e.target.value);
                    more(80);
                  }}
                >
                  {['全部', ...types].map((k) => (
                    <option key={k} value={k}>
                      {uiText(k)}
                    </option>
                  ))}
                </select>
                <input
                  placeholder={uiText('筛选资源路径')}
                  value={file}
                  onChange={(e) => find(e.target.value)}
                />
                <button onClick={() => fill('')}>{uiText('重置')}</button>
              </div>
              {!visible.length && (
                <div className="empty">
                  {uiText(mix ? '选择兼容同一角色原槽位的服装' : '当前范围没有同名文件')}
                </div>
              )}
              {visible.slice(0, limit).map((r) => (
                <div className="rule" key={r.k}>
                  <div className="desc">
                    <b title={uiText(r.path)}>{r.path.split('\\').at(-1)}</b>
                    <small title={uiText(r.path)}>
                      {uiText(r.kind)} · {r.path}
                    </small>
                  </div>
                  <select
                    aria-label={uiText(r.path)}
                    value={!r.winner ? '-' : choices[r.k] === r.winner.id ? r.winner.id : ''}
                    onChange={(e) => choose({ ...choices, [r.k]: e.target.value })}
                  >
                    <option value="">
                      {uiText('默认 · ')}
                      {label(r.choices[0])}
                    </option>
                    {mix && <option value="-">{uiText('不使用')}</option>}
                    {r.choices.map((m) => (
                      <option key={m.id} value={m.id}>
                        {label(m)}
                      </option>
                    ))}
                  </select>
                </div>
              ))}
              {visible.length > limit && (
                <button onClick={() => more(limit + 100)}>{uiText('查看更多')}</button>
              )}
            </>
          )}
        </div>
      </div>
    </>
  );
}

export function Gallery({
  m,
  online,
  mods,
  open,
}: {
  m?: Local;
  online?: Online;
  mods: Local[];
  open?: (id: number) => void;
}) {
  const [data, set] = useState<Info>(),
    [index, move] = useState(0),
    [pic, load] = useState(''),
    [bad, fail] = useState(false);
  const id = online?.modId || m?.nexus;
  useEffect(() => {
    let off = false;
    if (id)
      details(id)
        .then((x) => {
          if (!off) set(x);
        })
        .catch(() => {});
    return () => {
      off = true;
    };
  }, [id]);
  const urls = [
    ...new Set([online?.pictureUrl || online?.thumbnailUrl, ...(data?.images || [])].filter(Boolean)),
  ] as string[];
  const local = m?.photos || (m?.cover ? 1 : 0);
  const count = local + urls.length;
  useEffect(() => {
    let off = false;
    load('');
    fail(false);
    if (m && index > 0 && index < local)
      run<string>('gallery', { id: m.id, index })
        .then((x) => {
          if (!off) load(x);
        })
        .catch(() => fail(true));
    return () => {
      off = true;
    };
  }, [index]);
  const url = index < local ? (index === 0 ? m?.cover : pic) : urls[index - local];
  return (
    <>
      <div className="bigpic gallery">
        {url && !bad ? (
          <img src={url} alt="" onError={() => fail(true)} />
        ) : (
          <div className="art">
            <Images />
          </div>
        )}
        {count > 1 && (
          <>
            <button title={uiText('上一张')} onClick={() => move((index + count - 1) % count)}>
              <ChevronLeft />
            </button>
            <button title={uiText('下一张')} onClick={() => move((index + 1) % count)}>
              <ChevronRight />
            </button>
            <span>
              {index + 1} / {count}
            </span>
          </>
        )}
      </div>
      {m && (
        <small>
          {uiText(m.group)}　·　{m.files.length}
          {uiText(' 个文件 ')}
        </small>
      )}
      {(m?.requires || []).map((s) => (
        <p key={s}>
          {uiText('前置：')}
          {uiText(s)} · {mods.some((o) => o.on && match(o, s)) ? '已启用' : '未启用'}
        </p>
      ))}
      {data?.needs?.map((r, i) => (
        <div key={i} className="need">
          <span>
            {uiText('前置：')}
            {r.modName}
          </span>
          {r.gameId === 5329 && r.modId > 0 && (
            <button className="link" onClick={() => open?.(r.modId)}>
              {mods.some((o) => o.nexus === r.modId) ? '已入库' : '查看'}
            </button>
          )}
          {r.notes && (
            <small>
              <NexusText text={r.notes} />
            </small>
          )}
        </div>
      ))}
    </>
  );
}

type RecoveryProps = {
  openTrash: boolean;
  purge: (items: { id: string; name: string; size: number }[]) => void;
  mods: Local[];
  back: () => void;
  action: (op: string, args?: Record<string, unknown>, message?: string) => void;
  apply: (plan: Plan) => void;
};
export function Recovery({ mods, back, action, apply, purge, openTrash }: RecoveryProps) {
  const [snap, set] = useState<{
      history: { time: number; plan: Plan }[];
      removed: { id: string; name: string; size: number }[];
    }>(),
    [space, stats] = useState<{ archives: number; duplicates: string[][] }>(),
    [error, fail] = useState('');
  const [audit, report] = useState<{
    issues: string[];
    count: number;
    total: number;
    changed: boolean;
    opaque: number;
  }>();
  const [scanning, scanningSet] = useState(false);
  const [probe, probeSet] = useState<Plan>(),
    [start, remember] = useState<Plan>();
  const [tab, select] = useState(openTrash ? 1 : 0);
  const name = (id: string) => mods.find((m) => m.id === id)?.name || '已移除';
  const size = (n: number) => (n / 1048576).toFixed(1) + ' MB';
  useEffect(() => {
    run<NonNullable<typeof snap>>('snapshots')
      .then(set)
      .catch((e) => fail(String(e)));
    stats(undefined);
    report(undefined);
  }, [mods]);
  return (
    <>
      <div className="row">
        <button className="icon" title={uiText('返回')} onClick={back}>
          <ArrowLeft />
        </button>
        <h1>{uiText('维护与恢复')}</h1>
      </div>
      <div className="segment fit">
        {['配置快照', '回收站', '空间与重复', '故障排查', '部署检查'].map((s, i) => (
          <button key={i} className={i === tab ? 'selected' : ''} onClick={() => select(i)}>
            {uiText(s)}
          </button>
        ))}
      </div>
      {error && <p className="warn">{uiText(error)}</p>}
      {tab === 0 && (
        <>
          {snap?.history.map((h, i) => (
            <article key={i}>
              <History />
              <div className="desc">
                <b>{new Date(h.time).toLocaleString()}</b>
                <small>{h.plan.map((m) => name(m.id)).join('、') || '全部关闭'}</small>
              </div>
              <button
                disabled={h.plan.some((p) => !mods.some((m) => m.id === p.id))}
                onClick={() => apply(h.plan)}
              >
                {uiText('恢复配置 ')}
              </button>
            </article>
          ))}
          {!snap?.history.length && <div className="empty">{uiText('首次更改启用组合后生成快照')}</div>}
        </>
      )}
      {tab === 1 && (
        <>
          {!!snap?.removed.length && (
            <div className="row binInfo">
              <small>
                {snap.removed.length}
                {uiText(' 个模组 · ')}
                {size(snap.removed.reduce((n, m) => n + m.size, 0))}
              </small>
              <div className="space" />
              <button className="deleteAction" onClick={() => purge(snap.removed)}>
                {uiText('清空回收站 ')}
              </button>
            </div>
          )}
          {snap?.removed.map((m) => (
            <article key={m.id}>
              <div className="desc">
                <b>{m.name}</b>
                <small>{size(m.size)}</small>
              </div>
              <button onClick={() => action('restore', { id: m.id }, '已恢复到模组库')}>
                {uiText('还原')}
              </button>
              <button className="deleteAction" onClick={() => purge([m])}>
                <Trash2 />
                {uiText('彻底删除 ')}
              </button>
            </article>
          ))}
          {!snap?.removed.length && <div className="empty">{uiText('回收站为空')}</div>}
        </>
      )}
      {tab === 2 && (
        <>
          <div className="row">
            <b>
              {uiText('模组库 ')}
              {size(mods.reduce((n, m) => n + m.size, 0))}
            </b>
            <small>
              {uiText('回收站 ')}
              {size(snap?.removed.reduce((n, m) => n + m.size, 0) || 0)}
            </small>
            {space && (
              <small>
                {uiText('下载目录 ')}
                {size(space.archives)}
              </small>
            )}
            <div className="space" />
            <button
              onClick={() =>
                run<NonNullable<typeof space>>('storage')
                  .then(stats)
                  .catch((e) => fail(String(e)))
              }
            >
              {uiText('扫描重复 ')}
            </button>
          </div>
          {space?.duplicates.map(([a, b]) => (
            <article key={b}>
              <div className="desc">
                <b>{name(b)}</b>
                <small>
                  {uiText('与「')}
                  {name(a)}
                  {uiText('」内容一致')}
                </small>
              </div>
              <button
                disabled={mods.find((m) => m.id === b)?.on}
                onClick={() => action('remove', { id: b }, '已移入回收站')}
              >
                {uiText('移除副本 ')}
              </button>
            </article>
          ))}
          {space && !space.duplicates.length && (
            <div className="empty">{uiText('没有重复的模组资源')}</div>
          )}
        </>
      )}
      {tab === 4 && (
        <>
          <div className="row">
            <button
              className="primary"
              disabled={scanning}
              onClick={async () => {
                fail('');
                scanningSet(true);
                try {
                  report(await run<NonNullable<typeof audit>>('audit'));
                } catch (e) {
                  fail(String(e));
                } finally {
                  scanningSet(false);
                }
              }}
            >
              {uiText(scanning ? '检查中…' : '核对托管文件')}
            </button>
            {audit && (
              <b>
                {audit.total}
                {uiText(' 个文件 · ')}
                {audit.count}
                {uiText(' 个异常 ')}
              </b>
            )}
          </div>
          {audit?.changed && (
            <p className="warn">{uiText('游戏版本已变化，请确认加载器和模组版本。')}</p>
          )}
          {audit?.issues.map((s, i) => (
            <p key={i} className="issue" style={{ overflowWrap: 'anywhere' }}>
              {uiText(s)}
            </p>
          ))}
          {!!audit?.opaque && (
            <p>
              {audit.opaque}
              {uiText(' 个 PAK 仅核对文件内容，不判断包内兼容性。')}
            </p>
          )}
        </>
      )}
      {tab === 3 && (
        <>
          <p>{uiText('适用于单个模组引起的异常。每次应用一半候选，进游戏测试后退出，再记录结果。')}</p>
          {probe ? (
            <>
              <article>
                <div className="desc">
                  <b>
                    {uiText(probe.length === 1 ? '重点检查' : '待排查')}：{probe.length}
                    {uiText(' 项 ')}
                  </b>
                  <small>{probe.map((x) => name(x.id)).join('、')}</small>
                </div>
                {probe.length > 1 && (
                  <button onClick={() => apply(probe.slice(0, Math.ceil(probe.length / 2)))}>
                    {uiText('应用前半组 ')}
                  </button>
                )}
                <button
                  onClick={() => {
                    if (start) apply(start);
                    probeSet(undefined);
                  }}
                >
                  {uiText('恢复原配置 ')}
                </button>
              </article>
              {probe.length > 1 && (
                <div className="actions">
                  <button onClick={() => probeSet(probe.slice(0, Math.ceil(probe.length / 2)))}>
                    {uiText('前半组有异常 ')}
                  </button>
                  <button onClick={() => probeSet(probe.slice(Math.ceil(probe.length / 2)))}>
                    {uiText('前半组正常 ')}
                  </button>
                </div>
              )}
            </>
          ) : (
            <button
              disabled={current(mods).length < 2}
              onClick={() => {
                remember(current(mods));
                probeSet(current(mods));
              }}
            >
              {uiText('开始分组排查 ')}
            </button>
          )}
        </>
      )}
    </>
  );
}
