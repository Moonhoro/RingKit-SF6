import { run, type Local } from './bridge';

export type Info = {
  files: {
    fileId: number;
    name: string;
    uri: string;
    version: string;
    groupId: number;
    sqid?: string;
    primary?: number;
    size?: number;
    sizeInBytes?: string;
    description?: string;
    changelogText?: string;
    category: string;
  }[];
  images: string[];
  needs: { modId: number; gameId: number; modName: string; notes?: string }[];
};
// GraphQL returns changelogText as lines, including [] when there are no notes.
function normalizeInfo(raw: Info): Info {
  const files = Array.isArray(raw.files) ? raw.files : [];
  return {
    files: files
      .filter((f) => f && Number.isSafeInteger(f.fileId))
      .map((f) => {
        const notes: unknown = f.changelogText;
        const lines = Array.isArray(notes) ? notes : [notes];
        return {
          ...f,
          changelogText: lines
            .filter((s): s is string => typeof s === 'string' && !!s.trim())
            .join('\n')
            .trim(),
          version: typeof f.version === 'string' ? f.version : '',
          uri: typeof f.uri === 'string' ? f.uri : '',
          description: typeof f.description === 'string' ? f.description : undefined,
        };
      }),
    images: Array.isArray(raw.images) ? raw.images : [],
    needs: Array.isArray(raw.needs) ? raw.needs : [],
  };
}
const metadata = new Map<number, Promise<Info>>();
export function resetDetails() {
  metadata.clear();
}
export function details(id: number, refresh = false) {
  if (refresh) metadata.delete(id);
  if (!metadata.has(id))
    metadata.set(
      id,
      run<Info>('details', { nexus: id })
        .then(normalizeInfo)
        .catch((e) => {
          metadata.delete(id);
          throw e;
        }),
    );
  return metadata.get(id)!;
}

export type NextFile = Info['files'][number];
export function sameDownload(m: Local, f: NextFile) {
  const name = m.origin?.replace(/ \(\d+\)(?=\.[^.]+$)/, '');
  if (!name) return false;
  return (
    name.toLowerCase() === f.uri?.toLowerCase() ||
    (!!f.sqid && name.replace(/\.[^.]+$/, '').endsWith(' ' + f.sqid))
  );
}
export function successor(m: Local, data: Info) {
  const matches = (data.files || []).filter((f) => sameDownload(m, f));
  if (matches.length !== 1 || !matches[0].groupId) return;
  const old = matches[0];
  const candidates = data.files.filter(
    (f) =>
      f.groupId === old.groupId &&
      ['MAIN', 'OPTIONAL', 'UPDATE', 'MISC', 'MISCELLANEOUS'].includes(f.category) &&
      (/\.(zip|7z|rar|pak)$/i.test(f.uri) || (!!f.sqid && f.uri?.includes('/'))),
  );
  return candidates.length === 1 ? candidates[0] : undefined;
}
