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
