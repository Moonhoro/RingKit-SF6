import { uiText } from './i18n';
import { useEffect, useRef, useState } from 'react';
import { run } from './bridge';
import { CircleUserRound, ExternalLink, RefreshCw, LogIn } from 'lucide-react';
import { useStored } from './useStored';
import { resetDetails } from './nexus';

type Profile = {
  id: string;
  name: string;
  premium: boolean;
  adult: boolean;
  allowed: boolean | null;
  blur: boolean;
};
type Operation = 'sso' | 'account' | 'token' | 'adult' | 'disconnect';
export function useAccount(token: boolean, sync: () => Promise<unknown>) {
  const [profile, setProfile] = useState<Profile | null>(null);
  const [busy, setBusy] = useState<Operation | null>(null);
  const [error, setError] = useState('');
  const [automatic, setAutomatic] = useStored('ringkit.autoDownload', true);
  const pending = useRef(false);
  const current = useRef<Profile | null>(null);
  const scope = (p: Profile | null) => JSON.stringify([p?.id, p?.adult, p?.blur]);
  function update(p: Profile | null) {
    if (scope(current.current) !== scope(p)) resetDetails();
    current.current = p;
    setProfile(p);
  }
  async function connect(op: Operation, args: Record<string, unknown> = {}) {
    if (pending.current) return false;
    pending.current = true;
    setBusy(op);
    setError('');
    try {
      const next = await run<Profile | null>(op, args);
      update(next);
      if (op === 'token' || op === 'sso' || op === 'disconnect') await sync();
      return !!next || op === 'disconnect';
    } catch (e) {
      if (op !== 'token' && op !== 'sso') update(null);
      setError(String(e));
      return false;
    } finally {
      pending.current = false;
      setBusy(null);
    }
  }
  useEffect(() => {
    if (!token) return;
    if (!current.current) void connect('account');
    const timer = window.setInterval(() => void connect('account'), 15 * 60 * 1000);
    return () => clearInterval(timer);
  }, [token]);
  return {
    profile,
    scope: scope(profile),
    token,
    busy: !!busy,
    authorizing: busy === 'sso',
    error,
    setError,
    connect,
    automatic,
    setAutomatic,
    enabled: automatic && (!!profile || (token && busy === 'account')),
  };
}
function Switch({
  title,
  on,
  disabled,
  change,
}: {
  title: string;
  on: boolean;
  disabled: boolean;
  change: () => void;
}) {
  return (
    <button
      className={'toggle ' + (on ? 'on' : '')}
      role="switch"
      aria-label={uiText(title)}
      aria-checked={on}
      disabled={disabled}
      onClick={change}
    >
      {uiText(on ? '已开启' : '已关闭')}
      <i />
    </button>
  );
}
export function Account({
  account: a,
  testing,
}: {
  account: ReturnType<typeof useAccount>;
  testing: boolean;
}) {
  const [edit, open] = useState(false);
  const [key, setKey] = useState('');
  const p = a.profile;
  const login = () => {
    if (!testing) {
      void a.connect('sso');
      return;
    }
    open(true);
    a.setError('');
    void run('nexusLogin').catch(() => a.setError('无法打开登录窗口，请改用浏览器获取密钥。'));
  };
  async function pasteAndConnect() {
    let pasted = '';
    try {
      pasted = (await navigator.clipboard.readText()).trim();
    } catch {
      a.setError('无法读取剪贴板，请在输入框按 Ctrl+V。');
      return;
    }
    if (!/^[A-Za-z0-9._~+=\/-]{24,2048}$/.test(pasted)) {
      a.setError('请先复制 N 网个人 API Key。');
      return;
    }
    if (await a.connect('token', { key: pasted })) close();
  }
  const close = () => {
    open(false);
    setKey('');
    a.setError('');
  };
  return (
    <div className="nexusAccount">
      <div className="option">
        <CircleUserRound />
        <div>
          <b>{p ? p.name : 'Nexus Mods'}</b>
          <p>
            {uiText(
              a.authorizing
                ? '请在浏览器中确认授权'
                : p
                  ? 'Nexus Mods · ' + (p.premium ? 'Premium' : '普通账号')
                  : a.token
                    ? a.busy
                      ? '正在验证账号…'
                      : '密钥已保存，尚未验证'
                    : testing
                      ? '个人测试版 · 密钥仅保存在本机'
                      : '在浏览器授权，无需复制密钥',
            )}
          </p>
        </div>
        {a.token && (
          <button
            className="icon"
            title={uiText('刷新账号')}
            aria-label={uiText('刷新账号')}
            disabled={a.busy}
            onClick={() => void a.connect('account')}
          >
            <RefreshCw />
          </button>
        )}
        {a.token && (
          <button
            disabled={a.busy}
            onClick={() => {
              close();
              void a.connect('disconnect');
            }}
            title={uiText('移除本机密钥，不会退出官网账号')}
          >
            {uiText('断开连接 ')}
          </button>
        )}
        {testing && !a.token && !edit && (
          <button className="link" onClick={() => open(true)}>
            {uiText('已有密钥')}
          </button>
        )}
        {a.authorizing ? (
          <button onClick={() => void run('ssoCancel').catch((e) => a.setError(String(e)))}>
            {uiText('取消授权')}
          </button>
        ) : (
          !edit && (
            <button disabled={a.busy} className={p ? '' : 'primary'} onClick={login}>
              <LogIn />
              {uiText(p ? '切换账号' : '登录 N 网')}
            </button>
          )
        )}
      </div>
      {testing && edit && (
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (await a.connect('token', { key: key.trim() })) close();
          }}
        >
          <div className="row">
            <label htmlFor="personal">{uiText('在 N 网登录，生成并复制个人 API Key')}</label>
            <span className="space" />
            <button
              type="button"
              className="link"
              onClick={() => void run('web', { target: 'token' }).catch((e) => a.setError(String(e)))}
            >
              {uiText('在浏览器获取 ')}
              <ExternalLink />
            </button>
          </div>
          <div className="actions">
            <input
              id="personal"
              type="password"
              autoComplete="off"
              value={key}
              placeholder={uiText('粘贴个人 API Key')}
              onChange={(e) => setKey(e.target.value)}
            />
            {!key.trim() ? (
              <button type="button" className="primary" disabled={a.busy} onClick={pasteAndConnect}>
                {uiText(a.busy ? '验证中…' : '粘贴并连接')}
              </button>
            ) : (
              <button type="submit" className="primary" disabled={a.busy}>
                {uiText(a.busy ? '验证中…' : '验证并连接')}
              </button>
            )}
            <button type="button" disabled={a.busy} onClick={close}>
              {uiText('取消 ')}
            </button>
          </div>
        </form>
      )}
      {a.error && <p role="alert">{uiText(a.error)}</p>}
      {p && (
        <>
          <div className="option">
            <div>
              <b>{uiText('自动下载并安装')}</b>
              <p>
                {uiText(
                  p.premium
                    ? '优先下载推荐主文件，版本不明确时由你选择。'
                    : '普通账号：如需官网确认，点一次 Slow Download 后自动安装。',
                )}
              </p>
            </div>
            <Switch
              title={uiText('自动下载并安装')}
              disabled={false}
              on={a.automatic}
              change={() => a.setAutomatic(!a.automatic)}
            />
          </div>
          <div className="option">
            <div>
              <b>{uiText('显示成人内容')}</b>
              {p.allowed !== true ? (
                <p>
                  {uiText(
                    p.allowed === null
                      ? '暂时无法核对内容权限，请刷新账号。'
                      : '请先在 N 网账号设置中允许成人内容，再刷新账号。',
                  )}
                </p>
              ) : p.adult && p.blur ? (
                <p>{uiText('按 N 网偏好隐藏成人图片')}</p>
              ) : null}
            </div>
            <Switch
              title={uiText('显示成人内容')}
              disabled={a.busy || p.allowed !== true}
              on={p.adult}
              change={() => void a.connect('adult', { enabled: !p.adult })}
            />
          </div>
        </>
      )}
    </div>
  );
}
