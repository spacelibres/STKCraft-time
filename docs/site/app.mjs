import {languages,direction,resolvePreferences,translateText,themeRoles} from './core.mjs';
const [palettes,content]=await Promise.all(['brand/palettes.json','content.json'].map(async file=>{
 const response=await fetch(new URL(file,import.meta.url));if(!response.ok)throw new Error(`Unable to load ${file}`);return response.json();
}));
let saved={};try{saved=JSON.parse(localStorage.getItem('stkcraft.presentation.v1')||'{}');}catch{}
let preferences=resolvePreferences(Object.fromEntries(new URLSearchParams(location.search)),saved,navigator.language);
const textNodes=[...document.querySelectorAll('[data-message]')].map(node=>({node,source:node.textContent.trim()}));
const attrs=[...document.querySelectorAll('[aria-label]')].map(node=>({node,source:node.getAttribute('aria-label')}));
const palette=document.querySelector('#palette');
palettes.forEach((p,i)=>{const option=document.createElement('option');option.value=String(i);option.textContent=p.name;palette.append(option);});
const language=document.querySelector('#language');
for(const [code,name] of Object.entries(languages))language.add(new Option(name,code));
let messages={};
let revision=0;
async function switchLanguage(locale){
 const id=++revision;
 let catalog={};
 try{
  if(locale!=='en'){
   const response=await fetch(new URL(locale+'.json',import.meta.url));
   if(!response.ok)throw new Error('Translation unavailable');
   catalog=await response.json();
  }
 }catch{locale='en';}
 if(id!==revision)return;
 messages=catalog;
 preferences={...preferences,locale};
 render();
}
function render(){
 document.documentElement.dir=direction(preferences.locale);
 document.documentElement.lang=preferences.locale;document.documentElement.dataset.theme=preferences.mode;
 const roles=themeRoles(palettes[preferences.palette].colors,preferences.mode);
 Object.entries(roles).forEach(([key,value])=>document.documentElement.style.setProperty('--vi-'+key,value));
 textNodes.forEach(({node,source})=>node.textContent=translateText(source,preferences.locale,messages));
 attrs.forEach(({node,source})=>node.setAttribute('aria-label',translateText(source,preferences.locale,messages)));
 [...palette.options].forEach((option,i)=>option.textContent=translateText(palettes[i].name,preferences.locale,messages));
 document.querySelector('#language').value=preferences.locale;document.querySelector('#appearance').value=preferences.mode;palette.value=String(preferences.palette);
 try{localStorage.setItem('stkcraft.presentation.v1',JSON.stringify(preferences));}catch{}
}
language.addEventListener('change',()=>switchLanguage(language.value));
document.querySelector('#appearance').addEventListener('change',e=>{preferences={...preferences,mode:e.target.value};render();});
palette.addEventListener('change',e=>{preferences={...preferences,palette:Number(e.target.value)};render();});
document.querySelectorAll('[data-version]').forEach(node=>node.textContent='v'+content.version);
document.querySelector('#install').textContent='cargo add stkcraft-time@'+content.version;
document.querySelectorAll('[data-guide]').forEach(node=>node.href=content.source+'/blob/v'+content.version+'/'+node.dataset.guide);
await switchLanguage(preferences.locale);
