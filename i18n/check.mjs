// Validates i18n/<code>.json against catalog.json: every key present, same {} count and newlines.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const dir = path.dirname(fileURLToPath(import.meta.url));
const cat = JSON.parse(fs.readFileSync(path.join(dir, 'catalog.json'), 'utf8'));
const codes = process.argv.slice(2);
let bad = 0;
for (const code of codes) {
  const f = path.join(dir, code + '.json');
  if (!fs.existsSync(f)) { console.log(code, 'MISSING FILE'); bad++; continue; }
  let t; try { t = JSON.parse(fs.readFileSync(f, 'utf8')); } catch (e) { console.log(code, 'BAD JSON', e.message); bad++; continue; }
  const errs = [];
  for (const { en } of cat) {
    const v = t[en];
    if (typeof v !== 'string' || !v.trim()) { errs.push('missing: ' + JSON.stringify(en).slice(0, 60)); continue; }
    const n = (s) => (s.match(/\{\}/g) || []).length;
    if (n(v) !== n(en)) errs.push('placeholders: ' + JSON.stringify(en).slice(0, 60));
    if ((v.match(/\n/g) || []).length !== (en.match(/\n/g) || []).length) errs.push('newlines: ' + JSON.stringify(en).slice(0, 60));
  }
  const arr = (k, len) => { if (!Array.isArray(t[k]) || t[k].length !== len || t[k].some((x) => typeof x !== 'string' || !x)) errs.push(`${k} must be ${len} strings`); };
  arr('@months', 12); arr('@months_short', 12); arr('@weekdays', 7);
  for (const [k, need] of [['@date_long', ['{wd}', '{d}', '{mo}']], ['@date_short', ['{d}', '{mo}', '{y}']]])
    if (typeof t[k] !== 'string' || need.some((x) => !t[k].includes(x))) errs.push(`${k} must contain ${need.join(' ')}`);
  const extra = Object.keys(t).filter((k) => !k.startsWith('@') && !cat.some((c) => c.en === k));
  if (extra.length) errs.push(extra.length + ' unknown keys, e.g. ' + JSON.stringify(extra[0]).slice(0, 60));
  console.log(code, errs.length ? `${errs.length} problems:\n  ` + errs.slice(0, 12).join('\n  ') : 'ok');
  bad += errs.length ? 1 : 0;
}
process.exit(bad ? 1 : 0);
