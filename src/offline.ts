// Keep the 52 MB model out of the UI thread and load it only on demand.
const pair = { from: 'en', to: 'zh' };
let worker: Worker | undefined;
let seq = 0,
  idleTimer = 0;
let serial = Promise.resolve();
function release() {
  worker?.terminate();
  worker = undefined;
}

function rpc<T>(w: Worker, name: string, args: unknown[], transfer: Transferable[] = []) {
  return new Promise<T>((resolve, reject) => {
    const id = ++seq;
    const timeout = window.setTimeout(() => reject(Error('离线翻译超时')), 30000);
    w.onmessage = ({ data }) => {
      if (data.id !== id) return;
      clearTimeout(timeout);
      if (data.error) reject(Error(data.error.message || '离线翻译失败'));
      else resolve(data.result);
    };
    w.onerror = (e) => {
      clearTimeout(timeout);
      reject(Error(e.message));
    };
    w.postMessage({ id, name, args }, transfer);
  });
}
async function start() {
  const w = new Worker('/offline/translator-worker.js');
  worker = w;
  await rpc(w, 'initialize', [{ cacheSize: 0, useNativeIntGemm: false }]);
  const files = await Promise.all(
    ['model', 'lex', 'srcvocab', 'trgvocab'].map(async (name) => {
      const file = await fetch('/offline/' + name + '.bin');
      if (!file.ok) throw Error('缺少离线语言包');
      return file.arrayBuffer();
    }),
  );
  const [model, shortlist, src, tgt] = files;
  await rpc(w, 'loadTranslationModel', [pair, { model, shortlist, vocabs: [src, tgt] }], files);
  return w;
}

// An English source vocabulary cannot reliably encode Chinese character names.
function protect(source: string) {
  const terms: string[] = [];
  const text = source.replace(
    /\p{Script=Han}+|\b(?:C\d+|[vV]\d+(?:\.\d+)*|DLC|SF6|JP|REFramework|PAK)\b/gu,
    (token) => '[' + (100 + terms.push(token)) + ']',
  );
  function restore(out: string) {
    const used = new Set<number>();
    const translated = out
      .replace(/[\[【]\s*(1\d{2})\s*[\]】]/g, (token, n) => {
        const i = Number(n) - 101;
        if (!terms[i]) return token;
        used.add(i);
        return terms[i];
      })
      .trim();
    if (!translated || used.size !== terms.length) return source;
    return translated;
  }
  return { text, restore };
}

async function local(lines: string[]) {
  clearTimeout(idleTimer);
  try {
    const w = worker || (await start());
    const parts = lines.map(protect);
    const result = await rpc<{ target: { text: string } }[]>(w, 'translate', [
      { models: [pair], texts: parts.map(({ text }) => ({ text, html: false, qualityScores: false })) },
    ]);
    if (result.length !== parts.length) throw Error('离线翻译不完整');
    return result.map((r, i) => parts[i].restore(r.target.text));
  } catch (e) {
    release();
    throw e;
  } finally {
    idleTimer = window.setTimeout(release, 180000);
  }
}
export function offline(lines: string[]) {
  const result = serial.then(() => local(lines));
  serial = result.then(
    () => {},
    () => {},
  );
  return result;
}
