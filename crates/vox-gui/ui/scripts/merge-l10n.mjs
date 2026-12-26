import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = dirname(fileURLToPath(import.meta.url));
const uiDir = resolve(scriptDir, '..');
const repoRoot = resolve(uiDir, '../../..');
const messagesRoot = join(repoRoot, 'contracts/l10n/messages');
const outDir = join(uiDir, 'src/paraglide-input');
const locales = ['en', 'zh-Hans', 'ja', 'ko', 'es', 'pt-BR', 'de', 'fr'];
const namespaces = ['axis', 'vuv'];

mkdirSync(outDir, { recursive: true });

for (const locale of locales) {
  const merged = {};
  for (const ns of namespaces) {
    const filePath = join(messagesRoot, ns, `${locale}.json`);
    if (!existsSync(filePath)) continue;
    const raw = JSON.parse(readFileSync(filePath, 'utf8'));
    for (const [k, v] of Object.entries(raw)) {
      if (k.startsWith('$') || typeof v !== 'string') continue;
      merged[k] = v;
    }
  }
  const sorted = Object.fromEntries(
    Object.entries(merged).sort(([a], [b]) => a.localeCompare(b)),
  );
  writeFileSync(join(outDir, `${locale}.json`), `${JSON.stringify(sorted, null, 2)}\n`, 'utf8');
}
