// 固定lockとインストール済み配布物の権利情報を記録。再配布許諾の判定は行わない。
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';

const root = path.dirname(fileURLToPath(import.meta.url));
const lock = JSON.parse(fs.readFileSync(path.join(root, 'package-lock.json'), 'utf8'));
const packages = Object.entries(lock.packages).filter(([name]) => name).map(([name, info]) => {
  const location = path.join(root, name);
  const manifest = JSON.parse(fs.readFileSync(path.join(location, 'package.json'), 'utf8'));
  const licenses = fs.readdirSync(location).filter(file => /^(license|copying|notice)([.-]|$)/i.test(file))
    .filter(file => fs.statSync(path.join(location, file)).isFile()).map(file => ({ file,
      sha256: createHash('sha256').update(fs.readFileSync(path.join(location, file))).digest('hex') }));
  if (manifest.version !== info.version) throw new Error(`lock mismatch: ${name}`);
  return { name: manifest.name, version: manifest.version, license: manifest.license ?? info.license ?? null,
    repository: manifest.repository, integrity: info.integrity, licenseFiles: licenses };
});
process.stdout.write(JSON.stringify({ scope: 'development tools only; Node/Chrome are separate',
  packages, missingLicenseDeclaration: packages.filter(p => !p.license).map(p => p.name),
}, null, 2) + '\n');
