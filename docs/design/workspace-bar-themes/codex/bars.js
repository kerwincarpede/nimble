const themes=[
  ['Folio',2,'Strip','Minimal','An ink tab on warm paper for writers moving between drafts.',28,40,0,0,0,4,140,'Ink tab · slide','workspaceNames',
   ['262522 f5f3ee f5f3ee cfc9bd','f5f3ee 262522 262522 5a5752'],
   ['Carbon','Ochre'],['Amber light settles between charcoal ridges.','A white sun rises over folds of parchment.']],
  ['Porcelain',4,'Card','Minimal','An etched ring on frosted glass for a desktop full of colour.',36,46,8,11,26,16,210,'Ink ring · float','inlineDots',
   ['1b2529 fafcfb fafcfb c5e3df','fafcfb 1b2529 293a40 44555c'],
   ['Slip','Celadon'],['Fine silver curves trace six layers of smoked glass.','Pale sea glass bends the light into ribbons.']],
  ['Solstice',9,'Pill','Riced','A sun moves between stars for late sessions with an AI assistant.',38,46,10,19,24,24,265,'Sun · orbit','starTrack, usageTicks',
   ['291c42 fff6ff ffd287 dbc4ff','fff3e9 39204f b84917 713b99'],
   ['Aphelion','Perihelion'],['Three moons arc across a violet lake.','Peach light breaks over the far shore.']],
  ['Transit',11,'Rail','Riced','A lime stop on a midnight route for a second display in portrait.',40,48,0,0,0,18,235,'Station · travel','workspaceIcons, route, dial',
   ['0b2127 ebfffc cfff76 60eee3','ecfff6 0b292d 336809 006c6a'],
   ['Night line','First train'],['Two bright lines cross a harbour after dark.','The skyline cuts into a chartreuse morning.']]
].map(([name,i,shape,style,pitch,h,w,m,r,blur,pr,d,move,extra,pal,wall,desc],index)=>({
 name,i,shape,style,pitch,h,w,m,r,blur,pr,d,move,extra,pal,wall,desc,index,
 os:'macOS',mac:true,edge:i===11?'Left':'Top',day:i<5,mode:i===9?'Lowest balance':'By provider',
 current:0,other:3,volume:40,muted:false,awake:true,output:0,layout:0,custom:true,overrides:{0:0}
}))
function tokens(t){
  const [base,ink,accent,detail]=t.pal[+t.day].split(' ').map(x=>'#'+x)
  const [ok,warn,bad]=t.day?['#13704c','#925000','#b5223f']:['#80e4ad','#ffc17b','#ff8995']
  const tint=t.i===4?90:t.i===9?94:100
  return {base,ink,accent,detail,ok,warn,bad,sky:'#'+wallpapers[t.i].split(' ')[2],tint:tint+'%',h:t.h+'px',w:t.w+'px',m:t.m+'px',r:t.r+'px',blur:t.blur+'px',pr:t.pr+'px',d:t.d+'ms',ease:t.i%2?'cubic-bezier(.25,.9,.32,1)':'cubic-bezier(.2,.8,.2,1)'}
}
const vertical=edge=>['Left','Right'].includes(edge)
const cap=(k,body,label,cls='')=>`<button class="cap ${cls}" data-open="${k}" title="${label}" aria-label="${label}" aria-expanded="false">${body}</button>`
function aiCap(mode,n=58,stale=false){
  const low=mode==='Lowest balance'
  const readings=[n,100,94,90].map((value,i)=>({
    value,provider:providers[i],age:i===3?22:!i&&stale?20:0,
    limit:[n===0?'Weekly':'5 h','5 h','Premium interactions','Gemini 3 Pro'][i],
    reset:[n===58?'2h 10m':n===0?'now':'42m','4h 48m','17d','3h 12m'][i],
    behind:i===0&&n===58
  }))
  const closest=readings.filter(r=>r.value!==null).sort((a,b)=>a.value-b.value)[0]
  const shown=low?(n===null?[]:[closest]):readings
  function label(r){
    return r.provider+' · '+r.limit+' · '+(r.value===null?'No reading':r.value+'% left · resets in '+r.reset)+
      (r.behind?' · 12% behind pace · runs out at 11:20':'')+(r.age?' · '+r.age+' min old':'')
  }
  const body=shown.map(r=>{
    const colour=r.behind?'warn':r.value===null?'':tone(r.value)
    const hint=r===closest?'<small><span>'+r.limit+' · </span>'+r.reset+'</small>':''
    return `<span class="balance ${colour} ${r.age?'stale':''}" title="${label(r)}">${low?gauge(r.value,false,!!r.age)+'<span>'+r.provider+'</span>':mark(r.provider)}<strong>${r.behind?'<b class="behind">↘</b>':''}${r.value===null?'—':r.value+'%'}</strong>${hint}</span>`
  }).join('')
  const button=cap('ai',body||'AI —','AI usage: '+(shown.map(label).join(', ')||'no reading'),low?'lowest':'providers')
  const sample=n===null?'signin':stale?'staleClaude':n===7?'critical':n===24?'warning':''
  return sample?button.replace('<button','<button data-sample="'+sample+'"'):button
}
function batteryIcon(n,charge){
  return svg(`<rect x="1" y="5" width="19" height="14" rx="3"/><path d="M23 10v4"/><rect x="3" y="7" height="10" width="${n*.15}" rx="1" fill="currentColor" stroke="none"/>${charge?'<path d="M12 7 8 12h5l-4 5" stroke="var(--base)" stroke-width="2"/>':''}`)
}
const batt=(n=84,charge=true)=>cap('battery',batteryIcon(n,charge)+n+'%',`Battery: ${n}% · ${charge?'Charging':n===100?'Fully charged':'On battery'}`,charge||n===100?'ok':n<=20?'bad':'')
const volume=(v,m)=>cap('sound',icon(m?'mute':'Volume')+`<span>${v==null?'—':v+'%'}</span>`,'Volume: '+(v==null?'unavailable':v+'%')+(m?' · Muted':''))
const cup=`<button class="cap warn" data-cup aria-label="Let the display sleep" title="Display is kept awake. Click to let it sleep.">${icon('cup')}</button>`
const off=`<span class="cap" title="Window management is off. Turn it on from Workspaces in Nimble.">${icon('off')}</span>`
const errors=['Window management is off.','Turn on the AI usage widget on the Workspace bar page first.','The Workspace bar could not take the keyboard.','Open the AI usage panel to refresh it.','The Workspace bar can only turn display awake off.','This desktop has no service for keeping the display awake.']
const barError=(s,rail=false)=>`<span role="alert" class="cap warn" title="${s}">${icon('warn')}${rail?'':'<span>'+s+'</span>'}</span>`
function slots(t,rail,split,narrow,overflow=false){
  const size=rail?36:t.i===2?narrow?72:84:t.i===11?44:t.i===4?40:32
  const ids=overflow?[t.current,t.other,...Array.from({length:13},(_,i)=>i).filter(i=>![t.current,t.other].includes(i))].slice(0,9):[0,1,2,3,4]
  const keys=ids.map((k,j)=>{
    const name=spaces[k]||String(k+1),num=/^\d+$/.test(name)?name:k+1, current=k===t.current
    const text=`Workspace ${name} · ${current?'Current on this display. ':k===t.other?'Showing on another display. ':''}${wins[k]?.length||0} windows`
    let label=num
    if(k<5&&!overflow){
      if(t.i===2&&!rail)label=`<small>${num}</small><span>${name}</span>`
      if(t.i===9||t.i===11&&paths[name])label=`${icon(t.i===9?'star':name)}<small class="shortcut">${num}</small>`
    }
    return `${split&&j===3?'<span class="spacer"></span>':''}<button data-w="${k}" aria-label="Workspace ${name}" title="${text}" class="${k===t.other?'elsewhere':''} ${wins[k]?.length?'occupied':'empty'}" aria-pressed="${current}">${label}</button>`
  }).join('')
  return `<div class="slots ${split?'split':''} ${overflow?'overflow':''}" role="group" aria-label="Workspaces" style="--slot:${overflow?32:size}px"><div class="marker"><div>${t.i===9?rays:''}</div></div>${keys}${overflow?'<button data-more aria-label="4 more Workspaces" title="4 more Workspaces">+4</button>':''}</div>`
}
function systemCaps(t,narrow){
  return ['CPU','Memory'].map((x,k)=>{
    const value=k?61:(t.cpu??23)
    return cap(x.toLowerCase(),`<span class="glyph">${t.i===11?gauge(value):''}${icon(x)}</span>${narrow&&k?'':`<span>${value}%</span>`}`,x+': '+value+'%')
  }).join('')
}
function bar(t,edge=t.edge,mac=t.mac){
  const rail=vertical(edge),split=edge==='Top'&&mac,narrow=!mac
  const app=apps[t.current]?.[0]
  const front=`<span class="cap front" title="${app||''}">${app?icon(app)+(rail||narrow?'':app):''}</span>`
  const ai=t.os==='Windows'?'':aiCap(t.mode)
  const system=systemCaps(t,narrow)
  const device=(t.awake?cup:'')+batt()+volume(t.volume,t.muted)
  const clock=cap('clock',rail?'<b>09<br>41</b>':(narrow||t.i===9?'':'Mon 14 Dec')+'<b>09:41</b>','Mon 14 Dec · 09:41')
  return `<div class="bar ${edge} ${rail?'rail':'horizontal'} ${split?'notched':''} ${narrow?'narrow':''}"><div class="start">${front}${ai}</div>${slots(t,rail,split,narrow)}<div class="end">${system}${device}${clock}</div></div>`
}
function desktop(t){
  const menu=t.mac&&t.edge!=='Top'
  return `<div class="scene ${t.mac?'mac':'external'} ${t.edge}">${art(t.i)}${menu?'<div class="menubar"><strong>Finder　 File　 Edit　 View　 Go　 Window　 Help</strong><span>Mon 14 Dec　 09:41</span></div>':''}${t.mac?'<div class="camera"></div>':''}${bar(t)}<div class="tiles" aria-hidden="true">${windows(t.i,t.current)}</div></div>`
}
