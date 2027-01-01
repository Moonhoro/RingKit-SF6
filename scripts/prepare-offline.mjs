import { copyFile, stat } from 'node:fs/promises';
for (const name of [
  'translator-worker.js',
  'bergamot-translator-worker.js',
  'bergamot-translator-worker.wasm',
]) {
  await copyFile(
    new URL('../node_modules/@browsermt/bergamot-translator/worker/' + name, import.meta.url),
    new URL('../public/offline/' + name, import.meta.url),
  );
}
for (const [name, size] of Object.entries({
  model: 43849787,
  lex: 6506248,
  srcvocab: 806952,
  trgvocab: 772004,
})) {
  const file = await stat(new URL('../public/offline/' + name + '.bin', import.meta.url));
  if (file.size !== size) throw Error('Incomplete Mozilla model: ' + name);
}
