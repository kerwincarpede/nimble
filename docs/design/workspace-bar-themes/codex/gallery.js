const $=(s,el=document)=>el.querySelector(s), $$=(s,el=document)=>[...el.querySelectorAll(s)]
const sectionOf=e=>e.closest('section')
const themeOf=e=>themes[sectionOf(e)?.dataset.theme]||intro
const intro={...themes[1],name:'AI',day:false}
const edges=['Top','Bottom','Left','Right']
function choices(t,key,title,options){
  return `<div class="control"><small>${title}</small><div role="group" aria-label="${title}">${options.map((s,i)=>`<button data-set="${key}" data-value="${i}" aria-pressed="${typeof t[key]==='boolean'?+t[key]===i:t[key]===s}">${s}</button>`).join('')}</div></div>`
}
const modes=['By provider','Lowest balance'],systems=['macOS','Windows','Linux']
function controls(t){
  return choices(t,'mac','Display',['External','Notched MacBook'])+choices(t,'edge','Edge',edges)+choices(t,'day','Wallpaper',t.wall)
}
function crops(t){
  return ["Top",...edges].map((edge,k)=>`<div class="cropWrap"><div class="label">${k?edge+" · External":"Top · Notched MacBook"}</div><div class="crop ${edge}"><div class="slice ${k>2?'side':k?'':'mac Top'}">${art(t.i)}${k?'':'<div class="camera"></div>'}${bar(t,edge,!k)}${k>2?`<div class="tiles" aria-hidden="true">${windows(t.i,0,true)}</div>`:''}</div></div></div>`).join('')
}
function sheet(t){
  const part=k=>k==='ai'&&t.os==='Windows'?'':panel(t,k,'',true)
  return `<div class="row"><div class="overviewFrame">${part('overview')}</div>${part('battery')}</div><div class="row">${part('cpu')}${part('memory')}${part('ai')}</div><div class="row">${part('sound')}${part('clock')}<div class="prints">${t.wall.map((n,k)=>`<button class="printChoice ${k?'daylight':'nightfall'}" data-set="day" data-value="${k}" aria-pressed="${+t.day===k}"><span>${art(t.i)}</span><strong>${n}</strong>${t.desc[k]}</button>`).join('')}</div></div>`
}
const benchSteps=[
 ['ring','Launch','Ghostty','Opening app…',1,'Ghostty'],['square','Launch','npm run dev','Running command…',2,'Code'],['tri','→ Switch','Studio','Opening URL…',3,'Web'],['diamond','Rearrange','Drafts','Opening folder…',3,'folder'],['bars','Rearrange','iA Writer','Placing window…',4,'Writing'],
 ['cross','Launch','Cancelling','Finishing current step…',3,'close'],['cross','Launch','Cancelled','3 of 5 settled',3,'close'],
 ['square','Launch','2 problems','1 unavailable · 1 window unplaced',5,'warn'],['diamond','Rearrange','Layout incomplete','1 failed',5,'warn'],
 ['ring','→ Switch','Switched to Writing','5 settled · Workspace 2',5,'check'],['bars','Rearrange','Writing arranged','5 settled · Workspace 2',5,'check'],['tri','Launch','Writing is ready','5 settled · Workspace 2',5,'check']
]
function bench(k){
  const [glyph,mode,title,sub,n,kind]=benchSteps[k]
  return `<div class="bench panel"><div class="ears"><span class="tile t${k%6}">${icon(glyph)}</span>Writing <small>${mode}</small><b>${n} / 5</b></div><div class="chin"><span class="tile t${k%6}">${icon(kind)}</span><div><strong>${title}</strong><small>${sub}</small></div>${kind==='warn'?'<button data-details>Details ↗</button>':kind==='check'?'<b class="ok">'+icon('check')+'</b>':gauge(n*20)+n*20+'%'}</div></div>`
}
const noticeTypes=['Drop','In the bar','All']
function notice(type,i){
  return `<div class="notice n${type}">${type===2?`<i style="transform:translateX(${i*100}%)"></i>${layouts.map((l,k)=>`<span class="${k===i?'selected':''}">${mini(k)}${l}</span>`).join('')}`:mini(i)+layouts[i]+(i===3?' · Studio':'')}</div>`
}
function settings(t){
  return `<div class="panel settings"><h4>Workspace bar · AI usage</h4>${choices(t,'mode','Show',modes)}
    <label class="between">Check every <select>${[1,2,5,10,15,30].map(n=>`<option ${n===5?'selected':''}>${n} min</option>`).join('')}</select></label>
    <div class="between">Claude · Personal ${tag('Paused')}</div>
    <div class="between">Codex · Work ${tag('Needs sign-in','warn')}<button data-connect>Reconnect</button></div>
    <details open><summary>Configure…</summary><small>Sign-in expired</small><label>Name <input value="Work"></label><label><input type="checkbox" role="switch" checked> Check usage</label>
    <details><summary>Connection details</summary>Existing profile · alex@example.com</details><button data-remove class="bad">Remove</button></details>
    <details><summary>Add account</summary>Codex <button data-connect>Sign in with browser</button><button data-connect>Use an existing profile</button></details></div>`
}
const fold=(name,body,open=false)=>`<details class="fold" ${open?'open':''}><summary>${name}</summary><div class="collection">${body}</div></details>`
function states(t){
  const p=(key,s,os='macOS')=>panel({...t,os},key,s)
  const sample=(title,body)=>`<div class="fixture"><div class="label">${title}</div><div class="sampleBar">${body}</div></div>`
  const samples=sample('Current · occupied · showing · empty',slots(t,false,false,true))+sample('13 Workspaces · overflow',slots(t,false,false,true,true))+
    sample('Management off · no readings',off+cap('cpu',icon('CPU')+'—','CPU unavailable')+cap('memory',icon('Memory')+'—','Memory unavailable')+volume(null,false)+'<span title="Unknown app">'+icon('square')+'</span>')+
    sample('Awake · charging · low · full · on battery',cup+batt()+batt(14,false)+batt(100,false)+batt(59,false))+sample('Muted · 40% · plugged in',volume(40,true)+cap('battery',batteryIcon(84,false)+'84%','Plugged in','ok'))+
    sample('Rail error · 12-hour clock',barError(errors[0],true)+cap('clock','<b>09<br>41 <small>AM</small></b>','09:41 AM'))+
    sample('Narrow · Windows',icon('Ghostty')+systemCaps({...t,cpu:23},true)+batt()+volume(40,false)+cap('clock','<b>09:41</b>','09:41'))+
    modes.map(mode=>sample(mode+' · normal, warning, critical, stale, unavailable',[58,24,7,42,null].map(n=>aiCap(mode,n,n===42)).join(''))).join('')
  const status=`<div class="panel variants"><h4>CPU</h4>${tag('High load','warn')} ${tag('Very high load','bad')}<h4>Memory</h4>${tag('Pressure warning','warn')} ${tag('Critical pressure','bad')}
    <h5>Linux monitors</h5>${['System Monitor','Task Manager','Mission Center','Resources'].map(n=>`<button data-monitor="${n}">Open ${n} ↗</button>`).join('')}${alertBox("Couldn't open Activity Monitor.")}<small>The button disappears if no monitor is installed.</small></div>`
  const batteryStates=`<div class="panel variants"><h4>Battery</h4>${['Fully charged','On power','Plugged in','On battery'].map(x=>tag(x)).join(' ')}${power.map((x,i)=>(i===0?'<h5>macOS</h5>':i===6?'<h5>Windows · Linux</h5>':'')+'<p>'+x+'</p>').join('')}</div>`
  const alerts=(title,list)=>`<div class="panel variants"><h4>${title}</h4>${list.map(alertBox).join('')}</div>`
  return `<div class="collection">${samples}</div>`+
    fold('AI usage · checks, sign-in and settings',p('ai','wait')+p('ai','busy')+p('ai','error')+p('ai','signin')+p('ai','empty','Linux')+p('ai','empty')+settings(t)+alerts('No reading',failures.map(x=>'No reading. '+x))+`<div class="panel variants"><h4>Other providers</h4>${mark('Local')} 71%<p>Show the shortest limit unless another reaches zero. A failed check or a reading over 15 minutes old shows as stale. Opening the panel checks any accounts due for an update. After a 429, wait 10, 20, then 30 minutes.</p></div>`,true)+
    fold('Readings · loading, empty and errors',p('cpu','measuring')+p('memory','measuring')+p('cpu','idle')+p('memory','idle')+status+p('battery','low')+p('battery','none')+batteryStates+p('sound','none')+p('sound','error')+p('sound','one')+alerts('Sound',soundErrors)+p('clock','empty')+`<div class="fixture"><div class="label">Linux · no swap or monitor</div>${p('memory','minimal','Linux')}</div>`+p('overview','loading')+p('overview','empty')+`<div class="fixture">${errors.map(x=>`<div class="sampleBar">${barError(x)}</div>`).join('')}</div>`)+
    fold('Bench progress · launch, switch and rearrange',[0,7,11,1,2,3,4,5,6,8,9,10].map(bench).join(''))+
    fold('Layout change · drop, in the bar and all',noticeTypes.map((x,i)=>`<div class="fixture"><div class="label">${x}</div>${notice(i,[3,1,2][i])}<button data-replay>Replay</button></div>`).join(''))
}
function spec(t){
  const tok=tokens(t)
  const entries=[
    ['Keys','⌥B or Alt+B enters the bar. Arrows move between Workspaces, Tab reaches readings and Esc returns focus. ⌥⇧T or Alt+Shift+T focuses the current layout.'],
    ['Top / bottom',`${t.h} px · ${t.m} px inset · ${t.r} px radius. ${t.i===2?'84 px tabs, 72 px on narrow screens and 68 px beside the camera.':''} ${t.i===9?'At the camera, split into two 19 px radius pills with 8 px clearance on each side. Bench progress hangs below on a stem.':t.i===4?'At the camera the card hangs flush from the top, 44 px high with 11 px lower corners.':'At the camera use '+Math.max(32,t.h)+' px.'} Reserve 180 × 32 px between slots 3 and 4.`],
    ['Left / right',`${t.w} px · ${t.m} px inset · ${t.i===9?23:t.r} px radius. On every edge except top, leave the menu beside the camera so system commands stay available.`],
    ['Bar / panels',`${tok.tint} base · ${t.blur} px blur · ${t.pr} px panel radius. 6 px gap, 10 px screen margin and 24 px shadow. Geist 13 px, tabular figures, Geist Mono labels. ${t.i===2?'Georgia headings and large readings.':''}`],
    ['Palette',Object.entries(tok).slice(0,7).map(([k,v])=>`<span class="swatch"><i style="background:${v}"></i>${k} ${v}</span>`).join('')],
    ['Readings',(t.i===2?'Ink':'Detail')+' for charts and meters, ink for even pace. CPU warns at 70%, critical at 90%, expires after 4 s. AI warns below 30% and turns red below 10%. Battery warns in red at 20%.'],
    ['Workspaces',`${t.move} · ${t.i===11?'A filled number badge marks an occupied station, an open badge an empty one. Without a workspaceIcons entry, show the number alone.':(t.i===9?'star':'dot')+' occupied · hollow empty.'} ${t.i===4?'Corner mark':'Outline'} for showing elsewhere. ${t.d} ms ${tok.ease}. Press to 94%. Reduce motion skips travel.`],
    ['Capsules','Tray · Workspaces alone in the centre. A bar error clears as soon as its Workspace changes. Other groups move between ends. The first account enables AI on macOS and Linux. Awake precedes Battery, Volume or Clock, whichever is first, or comes last. Keep the previous app when Nimble is in front.'],
    ['System','Windows hides AI. Windows and Linux hide pressure and omit swap when absent. No battery removes its capsule. Temperature requires macOS or UPower.'],
    ['Transient views','Bench runs under 300 ms flash the rim. Results hold for 1.55 s, problems for 4.2 s. Hover to hold. Layout notices last 0.5–5 s, normally 1.2 s. Hang from the camera, use a stem under a floating bar, a slab on a strip or a row in the bar. Hide both on rails and while panels are open.'],
    ['Drawing',['Five seeded mountain profiles, a flat sun and a flock in silhouette.','Six cubic Bézier veils with fourteen fine contour lines each.','Three elliptical orbits and seeded vertical reflections beneath layered mountains.','Three seeded rows of towers and two offset rail paths with station discs.'][t.index]],
    ['Prints',t.wall.map((n,k)=>n+' · '+t.desc[k]).join(' ')+' Render the seeded SVG symbol at 5120 × 3200 with centred cover cropping, then export the canvas as PNG.'],
    ['New fields','paletteLight, paletteDark, wallpaper, edgeSizes, panelPalette, chartInk, paceInk, resetHint, '+t.extra]
  ]
  return `<dl>${entries.map(([k,v])=>`<dt>${k}</dt><dd>${v}</dd>`).join('')}</dl>`
}
function themeSection(t){
  const id='codex-'+t.name.toLowerCase()
  return `<section class="${t.name}" id="${id}" data-theme="${t.index}">
  <div class="panorama">${art(t.i)}</div><div class="lead"><div><div class="eyebrow">0${t.index+1}　 /　 ${t.shape}　 ·　 ${t.style}</div><h2>${t.name}</h2></div><p>${t.pitch}</p></div>
  <div class="jump">${['Actual size','Panels','States','Spec'].map((x,i)=>`<a href="#${id}-${['bars','panels','states','spec'][i]}">${x}</a>`).join('')}</div>
  <div class="toolbar">${controls(t)}</div><div class="zoom"><button data-zoom>Fit desktop</button><button data-zone=".start">Apps</button><button data-zone=".slots">Workspaces</button><button data-zone=".end">Readings</button></div><div class="screen">${desktop(t)}</div>
  <div class="helper"><span>Tap a reading to pin its panel or the current Workspace for the overview.</span><div class="previewTools"><button data-bare>Show wallpaper</button></div></div><div class="previewOptions">
    <div><small>Bench</small><button data-run="quick">Quick launch</button><button data-run="success">Launch</button><button data-run="problem">With problems</button>
    </div><div><small>Layout notice</small>${noticeTypes.map((x,i)=>`<button data-notice="${i}">${x}</button>`).join('')}
    </div><div><small>Readings</small><button data-roll>Sample CPU</button><button data-awake>Toggle display awake</button><button data-error>Bar error</button></div>
    </div>
  <div class="sub" id="${id}-bars"><h3>Actual size</h3><span class="current">1　Code</span></div>
  <div class="scrollHint">Swipe across a bar. Tap any reading to open its panel at full size.</div><div class="crops">${crops(t)}</div>
  <div class="sub" id="${id}-panels"><h3>Panels</h3>${choices(t,'os','Panel platform',systems)}</div>
  <div class="sheet">${sheet(t)}</div>
  <div class="sub" id="${id}-states"><h3>States</h3><button data-expand>Expand all</button>${choices(t,'mode','AI capsule',modes)}</div>
  <div class="states">${states(t)}</div>
  <details class="fold spec" id="${id}-spec"><summary>Theme specification</summary><div>${spec(t)}</div></details>
  </section>`
}
$('nav').innerHTML=['AI',...themes.map(t=>t.name)].map(n=>`<a href="#codex-${n.toLowerCase()}">${n}</a>`).join('')
$('main').innerHTML=`<section id="codex-ai" class="intro"><div class="essay"><div class="eyebrow">Nimble　 /　 Workspace bar themes</div><h1>AI usage, <br>rethought</h1>
<p>An amber arrow flags a limit likely to run out early, and the lowest balance shows when it resets. The tick marks how much you’d have left at an even pace.</p>
<div class="modes">${modes.map(x=>`<div class="label">${x}</div><div class="sampleBar">${aiCap(x)}</div>`).join('')}</div><small>Sample readings · 14 December 2026</small></div>${panel(intro,'ai')}<div class="trouble">${['stale','wait','signin','empty'].map((key,i)=>`<div><div class="label">${['Stale','Waiting · 429','Needs sign-in','Not configured'][i]}</div>${panel(intro,'ai',key)}</div>`).join('')}</div></section>`+themes.map(themeSection).join('')
function applyTheme(section,t){
  section.classList.toggle('light',t.day)
  Object.entries(tokens(t)).forEach(([key,v])=>section.style.setProperty('--'+key,v))
}
function position(track){
  const active=$('[aria-pressed=true]',track),marker=track.firstElementChild
  if(!active||!track.offsetWidth)return
  marker.style.transform=`translate(${Math.round(active.offsetLeft+(active.offsetWidth-marker.offsetWidth)/2)}px,${Math.round(active.offsetTop+(active.offsetHeight-marker.offsetHeight)/2)}px)`
}
const narrowView=()=>matchMedia('(max-width:1060px)').matches
function frame(screen,zone){
  let target=$(zone,screen)
  if(zone==='.slots'&&target.matches('.split'))target=$('[aria-pressed=true]',target)
  if(zone==='.start'&&target.offsetWidth>screen.clientWidth)target=$('[data-open=ai]',target)||target
  const scene=screen.firstElementChild
  const {left,top,width,height}=target.getBoundingClientRect()
  const rect=scene.getBoundingClientRect()
  screen.scrollLeft=left-rect.left+(width-screen.clientWidth)/2
  if(zone==='.end'&&width>screen.clientWidth)screen.scrollLeft=left-rect.left
  screen.scrollTop=vertical(themeOf(screen).edge)?top-rect.top+(height-screen.clientHeight)/2:scene.matches('.Bottom')?scene.offsetHeight:0
}
function fit(screen){
  const scene=screen.firstElementChild
  const crop=narrowView()&&!screen.classList.contains('fit')
  screen.classList.toggle('zoomed',crop)
  const scale=crop?1:screen.clientWidth/scene.offsetWidth
  screen.style.height=crop?(vertical(themeOf(screen).edge)?'min(760px,80vh)':'300px'):scene.offsetHeight*scale+'px'
  scene.style.transform='scale('+scale+')'
  if(crop)frame(screen,vertical(themeOf(screen).edge)?'.bar':'.slots')
  else screen.scrollTop=screen.scrollLeft=0
}
const observer=new ResizeObserver(entries=>entries.forEach(({target})=>fit(target)))
function align(section){
  $$('.slots',section).forEach(position)
  const screen=$('.screen',section)
  if(screen)fit(screen)
}
$$('section').forEach(s=>{applyTheme(s,themeOf(s));align(s)})
$$('.screen').forEach(s=>observer.observe(s))
function highlight(){
  const active=$$('section').find(s=>s.getBoundingClientRect().bottom>120)
  $$('nav a').forEach(a=>a.toggleAttribute('aria-current',a.hash==='#'+active?.id))
}
addEventListener('scroll',highlight,{passive:true})
highlight()
