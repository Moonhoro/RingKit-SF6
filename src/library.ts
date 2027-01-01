import type { Local } from './bridge';

export type Plan = { id: string; extra: boolean; pins?: string[] }[];
export const current = (mods: Local[]): Plan =>
  mods
    .filter((m) => m.on)
    .sort((a, b) => a.priority - b.priority)
    .map((m) => ({ id: m.id, extra: !!m.extra, pins: m.pins || [] }));
export const isPak = (m: Pick<Local, 'files'> | undefined) =>
  !!m && m.files.some((f) => f.endsWith('.pak'));
export const part = (f: string) =>
  /hair|bang|ponytail/i.test(f)
    ? '发型'
    : /shoe|boot|sock/i.test(f)
      ? '鞋袜'
      : /glass|accessor|earring|hat|ribbon/i.test(f)
        ? '饰品'
        : /face|head|eyes?|makeup/i.test(f)
          ? '面部'
          : /skirt|pants?|shorts?|lower/i.test(f)
            ? '下装'
            : /cloth|shirt|dress|jacket|upper/i.test(f)
              ? '服装'
              : /color|palette|cmd|dye/i.test(f)
                ? '配色'
                : /body|skin/i.test(f)
                  ? '身体'
                  : /\.tex\./i.test(f)
                    ? '贴图'
                    : '其他';

export const formatBytes = (n: number) =>
  n < 1048576 ? Math.ceil(n / 1024) + ' KB' : (n / 1048576).toFixed(1) + ' MB';
export const modVersion = (m: Local) => m.source_version || m.version || '';
