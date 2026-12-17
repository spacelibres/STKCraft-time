import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolvePreferences,translateText,themeRoles} from '../core.mjs';
const read=name=>readFileSync(new URL('../'+name,import.meta.url),'utf8');
const messages=JSON.parse(read('zh-CN.json'));
test('every marked portal sentence has a Chinese translation',()=>{
 const html=read('index.html');
 const marked=[...html.matchAll(/<[^>]+\sdata-message(?:="[^"]*")?[^>]*>([^<]+)</g)].map(m=>m[1].trim());
 assert.ok(marked.length>30);
 for(const text of marked)assert.ok(messages[text],text);
});
test('time portal localization preserves raw epochs and identifiers',()=>{
 assert.equal(resolvePreferences({lang:'zh-CN'},null,'en').locale,'zh-CN');
 assert.equal(translateText('Scientific time','zh-CN',messages),'科学时间');
 for(const raw of ['2016-12-31T23:59:60.5Z','536500868.6839298','TimeContext','NAIF ET'])assert.equal(translateText(raw,'zh-CN',messages),raw);
});
test('palette provenance and release links are pinned',()=>{
 const provenance=JSON.parse(read('brand/provenance.json'));
 assert.match(provenance.commit,/^[a-f0-9]{40}$/);
 const palettes=JSON.parse(read('brand/palettes.json'));
 assert.equal(palettes.length,6);
 for(const p of palettes)for(const mode of ['dark','light'])assert.ok(themeRoles(p.colors,mode).background);
 const version=JSON.parse(read('content.json')).version;
 assert.ok(read('index.html').includes('cargo add stkcraft-time@'+version));
});

import {languages,direction,normalizeLocale as normalize} from '../core.mjs';
test('all 22 locales preserve placeholders, scientific examples and raw values',()=>{
 const load=locale=>JSON.parse(readFileSync(new URL('../'+locale+'.json',import.meta.url)));
 const keys=Object.keys(load('zh-CN')).sort();
 assert.deepEqual(Object.keys(languages),'zh-CN zh-TW en ja ko es fr de it pt ru ar fa he hi id nl pl th tr uk vi'.split(' '));
 assert.equal(normalize('zh-Hant-HK'),'zh-TW');
 assert.equal(normalize('zh-Hans-TW'),'zh-CN');
 assert.equal(normalize('pt_BR'),'pt');
 assert.equal(normalize('../../fr'),'en');
 for(const locale of Object.keys(languages)){
  assert.equal(normalize(locale),locale);
  assert.equal(direction(locale),['ar','he','fa'].includes(locale)?'rtl':'ltr');
  if(locale==='en')continue;
  const catalog=load(locale);
  assert.deepEqual(Object.keys(catalog).sort(),keys);
  for(const key of keys){
   const value=catalog[key];
   assert.ok(value.trim(),locale+' '+key);
   const tokens=s=>(s.match(/\{[A-Za-z]+\}|400,000|2016|2017-01-01|J2000|PCK00011|NaifEt|TimeContext|ScientificContext/g)??[]).sort();
   assert.deepEqual(tokens(value),tokens(key),locale+' '+key);
  }
  assert.equal(translateText('Language',locale,catalog),catalog.Language);
  for(const raw of ['-0.000000001','536500868.6839298','2016-12-31T23:59:60.5Z','IAU_MOON'])assert.equal(translateText(raw,locale,catalog),raw);
 }
});
