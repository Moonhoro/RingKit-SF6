import { uiText, currentLanguage } from './i18n';
import { Providers, translate } from './providers';
import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { run } from './bridge';
import { Languages } from 'lucide-react';

const languageKey = 'ringkit.chinese';
const language = createContext({ chinese: true, toggle: () => {} });
export function Language({ children, preview = false }: { children: ReactNode; preview?: boolean }) {
  const parent = useContext(language);
  const [chinese, set] = useState(() =>
    preview
      ? parent.chinese
      : (localStorage.getItem(languageKey) ?? (currentLanguage() === 'en' ? 'off' : 'on')) !== 'off',
  );
  function toggle() {
    if (!preview) localStorage.setItem(languageKey, chinese ? 'off' : 'on');
    set(!chinese);
  }
  return <language.Provider value={{ chinese, toggle }}>{children}</language.Provider>;
}
export function LanguageSwitch({
  settings = false,
  preview = false,
}: {
  settings?: boolean;
  preview?: boolean;
}) {
  const { chinese, toggle } = useContext(language);
  if (settings)
    return (
      <div className="option">
        <Languages />
        <div>
          <b>{uiText('N 网自动翻译')}</b>
          <p>{uiText('在线额度用完或连接失败时自动改用下一项，最后使用离线翻译。')}</p>
          <Providers />
        </div>
        <button
          role="switch"
          aria-label={uiText('N 网自动翻译')}
          className={'toggle ' + (chinese ? 'on' : '')}
          aria-checked={chinese}
          onClick={toggle}
        >
          {uiText(chinese ? '已开启' : '已关闭')}
          <i />
        </button>
      </div>
    );
  return (
    <button
      className={preview ? '' : 'locale ' + (chinese ? 'active' : '')}
      aria-pressed={chinese}
      title={uiText(chinese ? '显示原文' : '翻译成简体中文')}
      onClick={toggle}
    >
      <Languages />
      {uiText(preview ? (chinese ? '查看原文' : '翻译成中文') : chinese ? '中文' : '原文')}
    </button>
  );
}

export const fighters: Record<string, string> = {
  JP: 'JP',
  雅丝米: 'Yasmine',
  阿琼: 'Arjun',
  春丽: 'Chun',
  嘉米: 'Cammy',
  蛛俐: 'Juri',
  隆: 'Ryu',
  肯: 'Ken',
  豪鬼: 'Akuma',
  不知火舞: 'Mai',
  特瑞: 'Terry',
  卢克: 'Luke',
  金佰莉: 'Kimberly',
  曼侬: 'Manon',
  桑吉尔夫: 'Zangief',
  达尔西姆: 'Dhalsim',
  迪杰: 'Dee Jay',
  莉莉: 'Lily',
  阿鬼: 'A.K.I',
  拉希德: 'Rashid',
  布兰卡: 'Blanka',
  玛丽莎: 'Marisa',
  古烈: 'Guile',
  爱德: 'Ed',
  本田: 'Honda',
  杰米: 'Jamie',
  维加: 'Bison',
  艾莲娜: 'Elena',
  沙加特: 'Sagat',
  深红毒蛇: 'Viper',
  阿历克斯: 'Alex',
  英格丽德: 'Ingrid',
};
// Fighter names should not be translated as ordinary English words.
const glossary: Record<string, string> = Object.fromEntries(
  Object.entries(fighters).map(([cn, en]) => [en.toLowerCase(), cn]),
);
Object.assign(glossary, {
  'chun-li': '春丽',
  'chun li': '春丽',
  chunli: '春丽',
  'a.k.i.': '阿鬼',
  aki: '阿鬼',
  'm. bison': '维加',
  'm.bison': '维加',
  'e. honda': '本田',
  'c. viper': '深红毒蛇',
  'mai shiranui': '不知火舞',
  'dee jay': '迪杰',
  deejay: '迪杰',
  'street fighter 6': '街霸 6',
  sf6: '街霸 6',
});
const pattern = new RegExp(
  '(?<![a-z])(' +
    Object.keys(glossary)
      .sort((a, b) => b.length - a.length)
      .map((k) => k.replaceAll('.', '\\.'))
      .join('|') +
    ')(?![a-z])',
  'gi',
);
const outfitTerms: Record<string, string> = {
  outfit: '服装',
  costume: '服装',
  skin: '皮肤',
  color: '配色',
  colour: '配色',
  pack: '包',
  hair: '头发',
  bikini: '比基尼',
  pajama: '睡衣',
  dress: '连衣裙',
  swimsuit: '泳装',
  hairstyle: '发型',
  classic: '经典',
  summer: '夏日',
  winter: '冬季',
  alternate: '替换',
  bundle: '合集',
  uniform: '制服',
};
function prepare(source: string) {
  const named = source.replace(pattern, (name) => glossary[name.toLowerCase()]);
  // Translate common short outfit titles without spending the daily allowance.
  const basic = named.replace(
    /\b(outfits?|costumes?|skins?|colou?rs?|packs?|hair|bikini|pajamas?|dress|swimsuit|hairstyle|classic|summer|winter|alternate|bundle|uniform)\b/gi,
    (word) => outfitTerms[word.toLowerCase().replace(/(?<!s)s$/, '')] || word,
  );
  if (!/[a-z]/i.test(basic.replace(/\b(?:[cv]\d[\d.]*|JP|PAK|REFramework|DLC|MODS?)\b/gi, '')))
    return { local: basic.replace(/(?<=\p{Script=Han}) +(?=\p{Script=Han})/gu, ''), send: '' };
  return { local: '', send: named };
}
const cacheKey = 'ringkit.zh.cache.v1';
function loadCache() {
  try {
    return new Map<string, string>(JSON.parse(localStorage.getItem(cacheKey) || '[]'));
  } catch {
    return new Map<string, string>();
  }
}
const cache = loadCache();
function persist() {
  // Keep this independent of the library, presets and download history.
  if (cache.size > 1200)
    for (const key of cache.keys()) {
      if (cache.size <= 1000) break;
      cache.delete(key);
    }
  try {
    localStorage.setItem(cacheKey, JSON.stringify([...cache]));
  } catch {
    /* still usable for the session */
  }
}
export function cachedName(name: string) {
  const { local, send } = prepare(name);
  return local || cache.get(send) || name;
}
type Listener = (translated: string, error: string) => void;
type Entry = {
  key: string;
  listeners: Set<Listener>;
  running: boolean;
  single: boolean;
  priority: boolean;
};
const pending = new Map<string, Entry>();
const size = (s: string) => new TextEncoder().encode(s).length;
let timer: number | undefined,
  running = 0;
function schedule() {
  if (timer === undefined)
    timer = window.setTimeout(() => {
      timer = undefined;
      void flush();
    }, 40);
}
function subscribe(key: string, listener: Listener, priority: boolean) {
  let job = pending.get(key);
  if (!job) {
    job = {
      key,
      listeners: new Set(),
      running: false,
      single: key.includes('\n') || size(key) > 460,
      priority,
    };
    pending.set(key, job);
  }
  job.listeners.add(listener);
  job.priority ||= priority;
  schedule();
  return () => {
    job.listeners.delete(listener);
    if (!job.listeners.size && !job.running && pending.get(key) === job) pending.delete(key);
  };
}
function complete(entry: Entry, value: string, error = '') {
  pending.delete(entry.key);
  if (value && value !== entry.key) cache.set(entry.key, value);
  entry.listeners.forEach((cb) => cb(value, error));
}
async function flush() {
  if (running >= 2) return;
  const ready = [...pending.values()]
    .filter((job) => !job.running)
    .sort((a, b) => +b.priority - +a.priority);
  if (!ready.length) return;
  const batch = [ready[0]];
  let bytes = size(batch[0].key);
  if (!batch[0].single) {
    for (const entry of ready.slice(1)) {
      if (entry.single || entry.priority !== batch[0].priority || batch.length >= 12) break;
      bytes += size(entry.key) + 1;
      if (bytes > 460) break;
      batch.push(entry);
    }
  }
  running++;
  batch.forEach((job) => (job.running = true));
  if (ready.length > batch.length) schedule();
  try {
    const lines = await translate(batch.map((e) => e.key));
    batch.forEach((job, i) => complete(job, lines[i]));
    persist();
  } catch {
    batch.forEach((job) => complete(job, '', '翻译暂不可用'));
  } finally {
    running--;
    schedule();
  }
}

export function HistoryName({ name }: { name: string }) {
  const { chinese } = useContext(language);
  return <>{chinese ? cachedName(name) : name}</>;
}

// Keep public URLs and technical filenames literal in install instructions.
export function NexusText({ text, detail = false }: { text: string; detail?: boolean }) {
  if (!detail) return <Translated text={text} />;
  const parts = text.split(
    /(https?:\/\/[^\s<>]+|(?:[\w.-]+[\\/])*[\w.-]+\.(?:pak|zip|rar|7z|dll|exe|lua|ini|json)\b)/gi,
  );
  return (
    <>
      {parts.map((part, i) => {
        if (i % 2 || !part.trim()) return part;
        return (
          <span key={i}>
            {part.match(/^\s*/)?.[0]}
            <Translated text={part.trim()} detail />
            {part.match(/\s*$/)?.[0]}
          </span>
        );
      })}
    </>
  );
}
function Translated({ text, detail = false }: { text: string; detail?: boolean }) {
  const { chinese } = useContext(language);
  const source = text.trim();
  const { local, send } = prepare(source);
  const [result, show] = useState({ key: '', value: '', error: '' });
  const [attempt, retry] = useState(0);
  const previous = result.key === send ? result : null;
  const value = local || previous?.value || cache.get(send);
  useEffect(() => {
    if (!chinese || !send || cache.has(send)) return;
    show({ key: send, value: '', error: '' });
    return subscribe(send, (value, error) => show({ key: send, value, error }), detail);
  }, [chinese, send, attempt, detail]);
  if (!chinese || !source) return <>{text}</>;
  if (value) return <span title={uiText(source)}>{value}</span>;
  return (
    <>
      {source}
      {detail &&
        (previous?.error ? (
          <button className="link retryTranslation" onClick={() => retry((n) => n + 1)}>
            {uiText(previous.error)}
            {uiText('，重试 ')}
          </button>
        ) : (
          <small>{uiText('翻译中…')}</small>
        ))}
    </>
  );
}

function plainText(raw: string) {
  return raw
    .replace(/\[(img|youtube|video|media|embed)(?:=[^\]]*)?\][\s\S]*?\[\/\1\]/gi, '')
    .replace(/\[(?:br|\/p|\*)\]/gi, '\n')
    .replace(
      /\[\/?(?:b|u|s|i|code|font|list|quote|color|size|center|left|right|url|spoiler|align|table|tr|td|h[1-6])(?:=[^\]]*)?\]/gi,
      '',
    )
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/&amp;/g, '&')
    .replace(/&nbsp;/g, ' ')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/\r/g, '')
    .replace(/\n\s*\n+/g, '\n\n')
    .trim();
}
function sections(raw: string) {
  const chunks: string[] = [];
  let remaining = plainText(raw);
  while (remaining) {
    const candidate = Array.from(remaining.slice(0, 1200)).slice(0, 900).join('');
    let cut = candidate.length;
    if (remaining.length > cut) {
      cut =
        [candidate.lastIndexOf('\n'), candidate.lastIndexOf('. ') + 1, candidate.lastIndexOf(' ')].find(
          (i) => i >= 350,
        ) || cut;
    }
    chunks.push(remaining.slice(0, cut).trim());
    remaining = remaining.slice(cut).trimStart();
  }
  return chunks;
}
export function Description({ id }: { id: number }) {
  const [parts, set] = useState<string[]>(),
    [count, more] = useState(0),
    [busy, wait] = useState(false),
    [error, fail] = useState(false);
  async function expand() {
    if (parts) {
      more(count ? 0 : 1);
      return;
    }
    wait(true);
    fail(false);
    try {
      const raw = await run<string>('description', { nexus: id });
      set(sections(raw));
      more(1);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="longDescription">
      <button className="link" disabled={busy} onClick={expand}>
        {uiText(busy ? '读取中…' : error ? '读取失败，重试' : count ? '收起说明' : '查看完整说明')}
      </button>
      {parts && count > 0 && (
        <>
          {!parts.length && <small>{uiText('没有更多文字说明')}</small>}
          {parts.slice(0, count).map((part, i) => (
            <p key={i}>
              <NexusText text={part} detail />
            </p>
          ))}
          {parts.length > count && <button onClick={() => more(count + 1)}>{uiText('继续阅读')}</button>}
        </>
      )}
    </div>
  );
}
