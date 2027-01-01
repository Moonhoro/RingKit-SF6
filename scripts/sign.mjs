// Run keygen privately on a trusted computer, NEVER as part of a build.
import {
  generateKeyPairSync,
  createPrivateKey,
  createPublicKey,
  sign,
  verify,
  createHash,
} from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const publicValue = (key) =>
  Buffer.from(key.export({ format: 'jwk' }).x, 'base64url').toString('base64');
const payload = (version, bytes) =>
  Buffer.from('RingKit-SF6/v' + version + '\n' + createHash('sha256').update(bytes).digest('hex'));
const command = process.argv[2];
if (command === 'keygen') {
  const folder = path.join(homedir(), '.ringkit-signing');
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  writeFileSync(path.join(folder, 'private.pem'), privateKey.export({ format: 'pem', type: 'pkcs8' }), {
    flag: 'wx',
    mode: 0o600,
  });
  writeFileSync(path.join(folder, 'public.txt'), publicValue(publicKey), { flag: 'wx' });
  console.log('Created signing files in ~/.ringkit-signing. Keep private.pem private.');
} else if (command === 'sign') {
  const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
  assert.equal(process.env.GITHUB_REF_NAME, 'v' + version);
  assert.match(version, /^\d+\.\d+\.\d+$/);
  const privateKey = createPrivateKey(process.env.RINGKIT_SIGNING_KEY);
  const publicKey = createPublicKey(privateKey);
  assert.equal(publicKey.asymmetricKeyType, 'ed25519');
  assert.equal(publicValue(publicKey), process.env.RINGKIT_UPDATE_PUBLIC_KEY);
  const message = payload(version, readFileSync('release/RingKit.exe'));
  const signature = sign(null, message, privateKey);
  assert.ok(verify(null, message, publicKey, signature));
  writeFileSync('release/RingKit.exe.sig', signature.toString('base64'));
} else if (command === 'test') {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const message = payload('0.1.0', Buffer.from('fixture'));
  const signature = sign(null, message, privateKey);
  assert.ok(verify(null, message, publicKey, signature));
  assert.ok(!verify(null, payload('0.1.1', Buffer.from('fixture')), publicKey, signature));
  assert.equal(Buffer.from(publicValue(publicKey), 'base64').length, 32);
} else throw Error('Choose test, keygen or sign');
