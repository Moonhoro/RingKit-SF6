import catalog from './en.json';
const dictionary: Record<string, string> = catalog;
const pref = 'ringkit.interface';
type Locale = 'zh' | 'en';
let language: Locale = localStorage.getItem(pref) === 'en' ? 'en' : 'zh';
function syncDocument() {
  document.documentElement.lang = language === 'zh' ? 'zh-CN' : 'en';
}
syncDocument();
export const currentLanguage = () => language;
export function setLanguage(code: Locale) {
  language = code;
  localStorage.setItem(pref, code);
  syncDocument();
}
function lookup(text: string) {
  const key = text.trim().replace(/\s+/g, ' ');
  if (Object.hasOwn(dictionary, key)) return text.replace(text.trim(), dictionary[key]);
  return text;
}
// Keep the canonical labels and values used in presets, filters and IPC unchanged.
export function uiText<T>(value: T): T {
  if (language !== 'en' || typeof value !== 'string' || !/\p{Script=Han}/u.test(value)) return value;
  const direct = lookup(value);
  if (direct !== value) return direct as T;
  return value
    .replace(/^已恢复上次配置，共启用 (\d+) 个模组$/, 'Setup restored · $1 active')
    .replace(
      /^已停用 (\d+) 个模组(并移除加载器)?，已保存配置快照$/,
      (_, n, l) => 'Disabled ' + n + (l ? ' and removed loader' : '') + ' · Snapshot saved',
    )
    .replace(
      /^恢复上次的 (\d+) 个模组及其加载顺序、槽位和文件覆盖规则$/,
      'Restore $1 mods, load order, slots and file overrides',
    )
    .replace(/^更新 RingKit 至 (.+)？$/, 'Update RingKit to $1?')
    .replace(
      /^RingKit 的部署已撤下。检测到 (.*)，请用原安装工具移除。$/,
      'Managed files removed. Use the original tool to remove $1.',
    )
    .replace(/^切换到「(.+)」会关闭：$/, 'Switching to “$1” will disable:')
    .replace(/^请先退出街霸 6，再更改模组。/, 'Exit Street Fighter 6 before changing mods.')
    .replace(/[\p{Script=Han}]+/gu, lookup) as T;
}
