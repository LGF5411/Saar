// Страница в настоящем Safari: node look/apple.js mac | iphone. Страницу открывает сама система, а проходит по сценам и проверяет себя
// страница (в неё вложен этот же скрипт из check.js); перед каждой сценой она просит сервер сделать снимок и ждёт его.
const http=require('http'),fs=require('fs'),path=require('path'),{execFileSync,execSync}=require('child_process');
const who=process.argv[2],root=path.join(__dirname,'../site'),out=path.join(__dirname,'../out',who),began=Date.now();fs.mkdirSync(out,{recursive:true});
const T={'.js':'text/javascript','.css':'text/css','.html':'text/html; charset=utf-8','.svg':'image/svg+xml','.woff2':'font/woff2','.png':'image/png','.jpg':'image/jpeg','.json':'application/json'};
const src=fs.readFileSync(__dirname+'/check.js','utf8'),scene=src.match(/p\.evaluate\((id=>\{const out=\[\],q=s=>[\s\S]*?return out\}),id\);/)[1],tail=src.match(/const low=await p\.evaluate\((\(\)=>\{[\s\S]*?return out\.slice\(0,6\)\})\);/)[1];
const probe=`<script>(()=>{const errs=[];addEventListener('error',e=>errs.push(String(e.message).slice(0,200)));addEventListener('unhandledrejection',e=>errs.push('promise: '+String(e.reason).slice(0,200)));
const old=console.error;console.error=(...a)=>{errs.push(a.join(' ').slice(0,200));old(...a)};
const wait=ms=>new Promise(r=>setTimeout(r,ms)),send=(at,data)=>fetch('/__look?at='+at,{method:'POST',body:JSON.stringify(data)});
const frames=ms=>new Promise(r=>{let n=0,t=performance.now(),f=()=>{n++;performance.now()-t<ms?requestAnimationFrame(f):r(Math.round(n*1000/(performance.now()-t)))};requestAnimationFrame(f)});
const scene=${scene};const tail=${tail};
addEventListener('load',async()=>{await wait(2200);const moving=document.getAnimations().filter(a=>a.playState==='running').length;
 for(const id of ['top','morning','copy','quick','call','game','night','tomorrow']){document.documentElement.style.scrollBehavior='auto';const e=document.getElementById(id);scrollTo(0,id==='top'?0:e.offsetTop+innerHeight*.06);
  await wait(id==='quick'?5200:id==='call'?5200:id==='morning'||id==='night'?2600:1000);let r;try{r=[...new Set(scene(id))]}catch(x){r=['проверка упала: '+x]}
  const f=document.getElementById('saar'),d=f&&f.contentDocument,fps=await frames(700);await send(id,{r,fps,size:[innerWidth,innerHeight,devicePixelRatio],island:d?d.body.innerText.replace(/\\s+/g,' ').slice(0,90):'?'});}
 for(const id of ['more','get','net','faq']){document.getElementById(id).scrollIntoView();await wait(300);if(id==='get'||id==='net')await send(id,{r:[]});}
 document.querySelectorAll('details').forEach(d=>d.open=true);await wait(300);await send('end',{r:tail(),errs:[...new Set(errs)].slice(0,5),moving,ua:navigator.userAgent});});})()</script>`;
let udid='',bad=0;const sh=(...a)=>execFileSync(a[0],a.slice(1),{encoding:'utf8',timeout:240000});
const shot=(at)=>{const raw=path.join(out,at+'.png'),to=path.join(out,at+'.jpg');try{if(who==='mac')sh('screencapture','-x',raw);else sh('xcrun','simctl','io',udid,'screenshot',raw);sh('sips','-s','format','jpeg','-s','formatOptions','70',...(who==='mac'?['-Z','1920']:['-Z','1400']),raw,'--out',to);fs.unlinkSync(raw);}catch(e){console.log('✗ снимок '+at+': '+String(e).slice(0,300));}};
const server=http.createServer((q,r)=>{const u=new URL(q.url,'http://x');if(u.pathname==='/__look'){let b='';q.on('data',d=>b+=d);q.on('end',()=>{const at=u.searchParams.get('at'),d=JSON.parse(b);if(at!=='end')shot(at);
  d.r.forEach(t=>{bad++;console.log(`✗ ${who} ${at}: ${t}`)});(d.errs||[]).forEach(t=>{bad++;console.log(`✗ ${who} ошибка: ${t}`)});console.log(`${who} ${at} ${Math.round((Date.now()-began)/1000)} с`,JSON.stringify({...d,r:undefined,errs:undefined}));r.end('ok');
  if(at==='end'){console.log(bad?`${bad} замечаний`:'всё чисто');setTimeout(()=>process.exit(0),300);}});return;}
 let p=decodeURIComponent(u.pathname);if(p.endsWith('/'))p+='index.html';const f=path.join(root,p);if(!fs.existsSync(f)){r.statusCode=404;return r.end()}
 r.setHeader('content-type',T[path.extname(f)]||'application/octet-stream');r.setHeader('cache-control','no-store');if(p==='/index.html')return r.end(fs.readFileSync(f,'utf8').replace(/<head>/,'<head>'+probe));fs.createReadStream(f).pipe(r)});
setTimeout(()=>{console.log('✗ не дождались за 5 минут');shot('stuck');process.exit(1)},300000);
server.listen(8099,'127.0.0.1',()=>{const url='http://localhost:8099/#ru';
 if(who==='mac'){console.log(sh('sw_vers').replace(/\s+/g,' '));sh('open','-a','Safari',url);return}
 const all=JSON.parse(sh('xcrun','simctl','list','devices','available','-j')).devices,list=Object.entries(all).filter(([k])=>/iOS/.test(k)).sort(([a],[b])=>b.localeCompare(a,'en',{numeric:true})).flatMap(([k,v])=>v.map(d=>({...d,os:k.split('.').pop()})));
 const d=list.find(d=>/^iPhone 1[5-9]( Pro)?$/.test(d.name))||list.find(d=>/^iPhone/.test(d.name));udid=d.udid;console.log(d.name,d.os);
 if(d.state!=='Booted')sh('xcrun','simctl','boot',udid);sh('xcrun','simctl','bootstatus',udid,'-b');console.log('включён за',Math.round((Date.now()-began)/1000),'с');sh('xcrun','simctl','openurl',udid,url);});
