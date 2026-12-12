// Collects every tr("en","ja","pt") call and 3-language Tr array from src/*.rs into i18n/catalog.json.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'src');
function lit(s, i) { // parse a Rust "..." literal starting at s[i] == '"'; returns [value, nextIndex]
  let v = '', j = i + 1;
  while (j < s.length && s[j] !== '"') {
    if (s[j] === '\\') {
      const c = s[j + 1];
      if (c === 'n') { v += '\n'; j += 2; }
      else if (c === 't') { v += '\t'; j += 2; }
      else if (c === 'u') { const e = s.indexOf('}', j); v += String.fromCodePoint(parseInt(s.slice(j + 3, e), 16)); j = e + 1; }
      else if (c === '\n' || c === '\r') { j += 2; while (/\s/.test(s[j])) j++; }
      else { v += c; j += 2; }
    } else v += s[j++];
  }
  return [v, j + 1];
}
const ws = (s, i) => { while (i < s.length && /\s/.test(s[i])) i++; return i; };
function three(s, i) { // expects "a", "b", "c" at i
  const out = [];
  for (let k = 0; k < 3; k++) {
    i = ws(s, i);
    if (s[i] !== '"') return null;
    const [v, n] = lit(s, i); out.push(v); i = ws(s, n);
    if (k < 2) { if (s[i] !== ',') return null; i++; }
  }
  return [out, i];
}
const seen = new Map();
for (const f of fs.readdirSync(dir).filter((f) => f.endsWith('.rs'))) {
  const s = fs.readFileSync(path.join(dir, f), 'utf8');
  const re = /(?<![\w.])tr\(|\[(?=\s*")/g; let m;
  while ((m = re.exec(s))) {
    const r = three(s, m.index + m[0].length);
    if (!r) continue;
    const close = s[ws(s, r[1])];
    if (m[0] === '[' && close !== ']') continue;
    if (m[0] !== '[' && close !== ')') continue;
    const [en, ja, pt] = r[0];
    if (m[0] === '[' && r[0].every(x => /^[a-z-]+$/.test(x))) continue; // font chains, not UI text
    if (!seen.has(en)) seen.set(en, { en, ja, pt, where: f });
  }
}
const list = [...seen.values()];
fs.writeFileSync(path.join(dir, '..', 'i18n', 'catalog.json'), JSON.stringify(list, null, 1));
console.log(list.length, 'strings;', list.reduce((a, x) => a + x.en.length, 0), 'chars');
