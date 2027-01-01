import { uiText } from './i18n';
import { useEffect, useState } from 'react';
import { run } from './bridge';
import { ChevronDown } from 'lucide-react';
import { offline } from './offline';

type KeyProvider = 'deepl' | 'azure';
type Provider = 'memory' | KeyProvider;
type Config = Record<KeyProvider, boolean>;
const labels = { memory: 'MyMemory', deepl: 'DeepL Free', azure: 'Azure F0', local: 'Mozilla 离线' };
const providers: Provider[] = ['memory', 'deepl', 'azure'];

const preference = 'ringkit.offlineOnly';
const statusKey = 'ringkit.translation.status';
type Block = { until: number; reason: string };
let keys: Promise<Config> | undefined;
let localOnly = localStorage.getItem(preference) === 'yes';
let last: Provider | 'local' | undefined;
const listeners = new Set<() => void>();
function notify() {
  listeners.forEach((fn) => fn());
}
function config() {
  return (keys ??= run<Config>('translation_config').catch(() => {
    keys = undefined;
    return { azure: false, deepl: false };
  }));
}
function load() {
  try {
    return JSON.parse(localStorage.getItem(statusKey) || '{}') as Partial<Record<Provider, Block>>;
  } catch {
    return {};
  }
}
const blocked = load();
function save() {
  try {
    localStorage.setItem(statusKey, JSON.stringify(blocked));
  } catch {
    /* Session state still works. */
  }
  notify();
}
function pause(p: Provider, error: unknown) {
  const msg = String(error);
  const [reason, seconds] = msg.includes('额度')
    ? (['额度已用完', p === 'memory' ? 3600 : 21600] as const)
    : msg.includes('授权')
      ? (['请检查密钥', 21600] as const)
      : msg.includes('限流')
        ? (['请求受限', 120] as const)
        : (['连接失败', 60] as const);
  blocked[p] = { reason, until: Date.now() + seconds * 1000 };
  save();
}
function reason(p: Provider) {
  const item = blocked[p];
  return item && item.until > Date.now() ? item.reason : '';
}

export async function translate(lines: string[]) {
  const enabled = localOnly ? null : await config();
  for (const provider of providers) {
    if (!enabled || localOnly) break;
    if (reason(provider) || (provider !== 'memory' && !enabled[provider])) continue;
    try {
      const response = await run<string>('translate', { summary: lines.join('\n'), provider });
      const output =
        lines.length === 1 ? [response.trim()] : response.split(/\r?\n/).map((s) => s.trim());
      if (output.length !== lines.length || output.some((s) => !s)) continue;
      last = provider;
      notify();
      return output;
    } catch (e) {
      pause(provider, e);
    }
  }
  const result = await offline(lines);
  last = 'local';
  notify();
  return result;
}

function KeyForm({
  provider,
  active,
  change,
}: {
  provider: KeyProvider;
  active: boolean;
  change: (c: Config) => void;
}) {
  const [show, setShow] = useState(false),
    [key, setKey] = useState(''),
    [region, setRegion] = useState(''),
    [error, fail] = useState(''),
    [busy, wait] = useState(false);
  const azure = provider === 'azure';
  async function submit(clear = false) {
    if (busy) return;
    wait(true);
    fail('');
    try {
      const next = await run<Config>('translation_key', {
        provider,
        key: clear ? '' : key.trim(),
        region: region.trim(),
      });
      keys = Promise.resolve(next);
      delete blocked[provider];
      save();
      change(next);
      setKey('');
      setRegion('');
      setShow(false);
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  return (
    <div>
      <div className="engineRow">
        <span>{uiText(labels[provider])}</span>
        <small>{uiText(active ? reason(provider) || '已配置' : '未配置')}</small>
        <button
          onClick={() => {
            setShow(!show);
            setKey('');
            fail('');
          }}
        >
          {uiText(show ? '取消' : active ? '更改' : '配置')}
        </button>
        {active && (
          <button disabled={busy} onClick={() => submit(true)}>
            {uiText('清除 ')}
          </button>
        )}
      </div>
      {show && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <p>
            {uiText(
              azure
                ? '仅填免费 F0 资源的密钥。工具无法识别计费层，付费资源可能产生费用。'
                : '仅使用 DeepL API Free 密钥（以 :fx 结尾）。',
            )}
          </p>
          <div className="actions">
            <input
              type="password"
              autoComplete="off"
              aria-label={uiText(labels[provider] + ' 密钥')}
              value={key}
              onChange={(e) => setKey(e.target.value)}
              placeholder="API Key"
            />
            {azure && (
              <input
                aria-label={uiText('Azure 区域')}
                value={region}
                onChange={(e) => setRegion(e.target.value)}
                placeholder={uiText('区域（全局留空）')}
              />
            )}
            <button className="primary" disabled={busy || !key.trim()}>
              {uiText('保存 ')}
            </button>
          </div>
          {error && <p className="warn">{uiText(error)}</p>}
        </form>
      )}
    </div>
  );
}
export function Providers() {
  const [expanded, expand] = useState(false),
    [enabled, set] = useState<Config>({ deepl: false, azure: false });
  const [, refresh] = useState(0);
  useEffect(() => {
    const update = () => refresh((x) => x + 1);
    const timer = window.setInterval(update, 30000);
    listeners.add(update);
    config().then(set);
    return () => {
      clearInterval(timer);
      listeners.delete(update);
    };
  }, []);
  return (
    <div className="translationSources">
      <button className="link" aria-expanded={expanded} onClick={() => expand(!expanded)}>
        {uiText(localOnly ? '仅离线' : '自动切换')}
        {uiText(last ? ' · 最近使用 ' + labels[last] : '')}
        <ChevronDown />
      </button>
      {expanded && (
        <div className="engineList">
          <div className="segment fit">
            {['自动切换', '仅离线'].map((s, i) => (
              <button
                key={s}
                className={localOnly === !!i ? 'selected' : ''}
                onClick={() => {
                  localOnly = !!i;
                  localStorage.setItem(preference, i ? 'yes' : 'no');
                  last = undefined;
                  notify();
                }}
              >
                {uiText(s)}
              </button>
            ))}
          </div>
          {!localOnly && (
            <>
              <div className="engineRow">
                <span>MyMemory</span>
                <small>{uiText(reason('memory') || '免密钥')}</small>
              </div>
              <KeyForm provider="deepl" active={enabled.deepl} change={set} />
              <KeyForm provider="azure" active={enabled.azure} change={set} />
            </>
          )}
          <div className="engineRow">
            <span>{uiText('Mozilla 离线')}</span>
            <small>{uiText('内置 · 不限字符')}</small>
          </div>
        </div>
      )}
    </div>
  );
}
