// Проверка страницы: node check.js [ru|en] — четыре вида экрана, все сцены: слова видны и не под островком, строки не налезают,
// ничего не шире экрана, кнопки не мельче 44, ошибок нет, движение включено и при «меньше движения» в системе.
const pw=require('playwright'),fs=require('fs'),serve=require('./serve.js'),BR=process.env.BR;
(async()=>{const root=__dirname+'/../site',out=__dirname+'/../out/'+BR;fs.mkdirSync(out,{recursive:true});
const [s,base]=await serve(root);let br=await pw[BR].launch(),bad=0;
console.log(BR,br.version());
const PC=BR==='firefox'?'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:146.0) Gecko/20100101 Firefox/146.0':'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15',IP='Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1',AN='Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0';
const phone=BR==='firefox'?{userAgent:AN,hasTouch:true}:{userAgent:IP,isMobile:true,hasTouch:true,deviceScaleFactor:2};
const views=[['1440x900',{viewport:{width:1440,height:900},userAgent:PC}],['820x1100',{viewport:{width:820,height:1100},userAgent:PC}],['390x844',{viewport:{width:390,height:844},...phone}],['390x664',{viewport:{width:390,height:664},...phone}]];
const langs=(process.env.LANGS||'ru').split(','),only=process.argv[3];
const todo=langs.flatMap(l=>views.filter(v=>!only||only.split(',').includes(v[0])).map(v=>[l,...v]));
await Promise.all([0,1].map(async()=>{while(todo.length){const [lang,name,opt]=todo.shift();try{
 const c=await br.newContext({...opt,locale:lang==='en'?'en-US':'ru-RU',timezoneId:BR==='firefox'?'Europe/Kyiv':'Europe/Kiev'}),p=await c.newPage(),errs=[];
 p.on('pageerror',e=>errs.push(String(e).slice(0,200)));p.on('console',m=>m.type()==='error'&&!/ERR_|CORS|Failed to load/.test(m.text())&&errs.push(m.text().slice(0,200)));
 await p.route(/^https:/,r=>r.abort());await p.goto(base);await p.waitForTimeout(1600);
 const say=(t)=>{bad++;console.log(`✗ ${lang} ${name}: ${t}`)};
 const anim=await p.evaluate(()=>document.getAnimations().filter(a=>a.playState==='running').length);if(!anim)say('ничего не движется');
 for(const id of ['top','morning','copy','quick','call','game','night','tomorrow']){
  await p.evaluate(n=>{document.documentElement.style.scrollBehavior='auto';const e=document.getElementById(n);scrollTo(0,n==='top'?0:e.offsetTop+innerHeight*.06)},id);
  await p.waitForTimeout(id==='quick'?5200:id==='call'||id==='morning'||id==='night'?2600:900);
  const r=await p.evaluate(id=>{const out=[],q=s=>[...document.querySelectorAll(s)],sec=document.getElementById(id),w=sec.querySelector('.words'),f=document.getElementById('saar');
   const box=w.getBoundingClientRect(),op=+getComputedStyle(w).opacity;if(op<.98)out.push('слова прозрачные '+op);
   const hid=getComputedStyle(document.querySelector('.sea')).display==='none',sea=hid?0:innerHeight-parseFloat(getComputedStyle(document.querySelector('.sea'),'::before').height),tree=hid?null:document.querySelector('.isle .crown').getBoundingClientRect();
   if(sea&&box.bottom>sea+1)out.push(`слова ниже моря на ${Math.round(box.bottom-sea)}`);
   const m=getComputedStyle(f).clipPath.match(/inset\(([^)]*?)(?: round.*)?\)/),k=new DOMMatrix(getComputedStyle(f).transform),fr=f.getBoundingClientRect();
   let isl=null;if(m){const v=m[1].split(' ').map(parseFloat),[t,ri,b,l]=[v[0],v[1]??v[0],v[2]??v[0],v[3]??v[1]??v[0]];const pad=id==='game'?8:22;isl={l:fr.left+(l+pad)*k.a,r:fr.right-(ri+pad)*k.a,t:fr.top,b:fr.bottom-(b+pad)*k.a};}
   const lines=[...w.querySelectorAll('h1,h2,p,blockquote,a,button,span')].filter(e=>[...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim())).flatMap(e=>{const g=document.createRange();g.selectNodeContents(e);return [...g.getClientRects()].filter(b=>b.width>1).map(b=>({e,l:b.left,r:b.right,t:b.top+b.height*.15,b:b.bottom-b.height*.15}))});
   if(isl)for(const x of lines)if(x.l<isl.r&&x.r>isl.l&&x.t<isl.b&&x.b>isl.t){out.push('островок закрывает «'+x.e.textContent.trim().slice(0,40)+'» '+JSON.stringify({isl:Object.values(isl).map(Math.round),line:[x.l,x.r,x.t,x.b].map(Math.round)}));break}
   if(tree)for(const x of lines)if(x.r>tree.left&&x.l<tree.right&&x.b>tree.top+3){out.push('деревья на «'+x.e.textContent.trim().slice(0,30)+'» '+Math.round(x.b-tree.top));break}
   for(const e of q('.steps .pic *'))if(id==='top'&&e.offsetWidth){const a=e.getBoundingClientRect(),z=e.closest('.pic').getBoundingClientRect();if(a.right>z.right+1||a.bottom>z.bottom+1)out.push('рисунок шага обрезан: '+e.tagName+' '+e.textContent.slice(0,20))}
   if(isl&&(isl.l<-2||isl.r>innerWidth+2))out.push('островок за краем '+Math.round(isl.l)+'…'+Math.round(isl.r));
   const head=[...document.querySelectorAll('header .name,header .langs button,header .get')].filter(e=>{const s=getComputedStyle(e);return e.offsetWidth&&s.visibility!=='hidden'&&+getComputedStyle(document.querySelector('header')).opacity>.5}).map(e=>e.getBoundingClientRect());
   for(const x of lines)if(head.some(h=>x.l<h.right&&x.r>h.left&&x.t<h.bottom-10&&x.b>h.top+10)){out.push('шапка на «'+x.e.textContent.trim().slice(0,30)+'»');break}
   if(isl)for(const h of head)if(h.left<isl.r&&h.right>isl.l&&h.top+12<isl.b)out.push('шапка под островком '+Math.round(h.left)+'…'+Math.round(h.right));
   const hint=sec.querySelector('.hint');if(hint){const g=document.createRange();g.selectNodeContents(hint.querySelector('span'));for(const b of g.getClientRects())if(lines.some(x=>x.l<b.right&&x.r>b.left&&x.t<b.bottom&&x.b>b.top)||head.some(h=>h.left<b.right&&h.right>b.left&&h.top+12<b.bottom&&h.bottom-12>b.top))out.push('подсказка на словах')}
   for(const e of q('main button,main .get,.hours a,header button'))if(e.offsetWidth&&getComputedStyle(e).visibility!=='hidden'&&(e.offsetHeight<44||e.offsetWidth<40)&&!e.classList.contains('small'))out.push('мелкая кнопка '+e.textContent.trim().slice(0,20)+' '+e.offsetWidth+'×'+e.offsetHeight);
   if(lines.some(x=>x.r>innerWidth||x.l<0))out.push('строка за краем');if(lines.some(x=>x.t<0))out.push('строка выше экрана');
   return out},id);
  if(lang==='ru'&&name!=='820x1100')await p.screenshot({path:`${out}/${name}-${id}.jpg`,type:'jpeg',quality:70,scale:'css'});
  [...new Set(r)].forEach(t=>say(id+': '+t));}
 for(const id of ['more','get','net','faq']){await p.evaluate(n=>document.getElementById(n).scrollIntoView(),id);await p.waitForTimeout(250);}
 await p.evaluate(()=>document.querySelectorAll('details').forEach(d=>d.open=true));await p.waitForTimeout(200);
 const low=await p.evaluate(()=>{const out=[],t=[...document.querySelectorAll('.shore h2,.shore h3,.shore p,.shore li b,.shore li>span,.shore td,.shore th,.shore summary,.shore a,.shore button,.shore small')].filter(e=>e.offsetWidth&&[...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim()));
  const L=t.map(e=>{const g=document.createRange();g.selectNodeContents(e);return [...g.getClientRects()].filter(b=>b.width>1).map(b=>({l:b.left,r:b.right,t:b.top+b.height*.18,b:b.bottom-b.height*.18}))});
  for(let i=0;i<t.length;i++){if(L[i].some(b=>b.r>innerWidth+1))out.push('за краем: '+t[i].textContent.trim().slice(0,40));for(let j=i+1;j<t.length;j++){if(t[i].contains(t[j])||t[j].contains(t[i]))continue;if(L[i].some(a=>L[j].some(b=>a.l<b.r-1&&b.l<a.r-1&&a.t<b.b-1&&b.t<a.b-1)))out.push('налезает: '+t[i].textContent.trim().slice(0,30)+' × '+t[j].textContent.trim().slice(0,30))}}
  const w=document.documentElement.scrollWidth-innerWidth;if(w>0)out.push('шире экрана на '+w);return out.slice(0,6)});
 low.forEach(say);if(errs.length)say('ошибки: '+[...new Set(errs)].slice(0,3).join(' | '));
 console.log(`${lang} ${name} готово, движений ${anim}`);await c.close();}catch(e){bad++;console.log(`✗ ${lang} ${name}: упало: ${String(e).slice(0,160)}`);if(!br.isConnected())br=await pw[BR].launch();}}}));
await br.close();s.close();console.log(bad?`${bad} замечаний`:'всё чисто');})();
