const layouts=['Nimble','Strip','Card','Islands','Pill','Rail']
const spaces=['Code','Writing','Web','Chat','Music']
const apps=[
  ['Ghostty','nimble — zsh'], ['iA Writer','Field notes'], ['Safari','Type specimen'], ['Slack','Design studio'], [null,'No windows']
]
const values={CPU:23,Memory:61,Battery:84,Volume:40,Claude:42}
const designs=[
 ['Eclipse','A halo of light follows your Workspace across the camera.','For MacBook users who hide the menu bar.',
  '121419 f8f9fb f8f9fb c7cbd2',32,6,16,88,24,'White disc','Glide',190,'balanceWings'],
 ['Firefly','A luminous key trails light between periwinkle dots.','For developers who navigate by icon.',
  '14152d f5f4ff a9afff 77f6dc',34,6,12,90,28,'Periwinkle key','Spring',250,'workspaceIcons, liveInk'],
 ['Folio','A single ink tab marks your place on a warm paper strip.','For writers who keep several drafts open.',
  'f5f3ee 262522 262522 5a5752',28,0,0,100,0,'Ink tab','Slide',140,'workspaceNames'],
 ['Overdrive','An amber wedge and segmented meters keep load in view.','For people watching a long build.',
  '1d1919 fff1da ffb242 54473e',30,0,0,100,0,'Amber wedge','Snap',165,'slant, meterSteps'],
 ['Porcelain','An etched outline floats over a sheet of frosted glass.','For designers working on busy desktops.',
  'fafcfb 1b2529 293a40 44555c',36,8,11,86,26,'Ink ring','Float',210,'inlineDots'],
 ['Sakura','Petals, rose keys and tiny graphs share a plum lacquer finish.','For people who match their editor to their wallpaper.',
  '291c30 fff0f6 ffb7ce d5bbff',38,8,13,94,20,'Blossom key','Bloom',260,'workspaceIcons, ornament, sparkline'],
 ['Pebble','A line and four stones sit beside the focused app.','For people who switch by position.',
  '202026 f9f8fa f9f8fa d5d4db',32,8,16,92,18,'Long dash','Stretch',200,'dotTrack'],
 ['Lagoon','A mint tide curls around the clock between two sea glass islands.','For ultrawide displays with a lot of open sky.',
  '0b3037 effffb 85ffda 4bbfb6',36,10,18,95,20,'Mint disc','Surge',245,'workspaceIcons, clockWave, dial'],
 ['Pinpoint','A fine underline leaves room for the time and Claude usage.','For small screens and quiet writing sessions.',
  'f5f6f2 222824 222824 435448',34,8,17,95,18,'Underline','Trace',175,'usageArc'],
 ['Solstice','A small sun moves between stars beside a lilac clock.','For late sessions with an AI assistant.',
  '291c42 fff6ff ffd287 dbc4ff',38,10,19,94,24,'Sun','Orbit',265,'starTrack, usageTicks'],
 ['Margin','Line numbers and a shaded row turn the rail into an editor gutter.','For people who need every line of code.',
  'f2f2f2 202127 202127 4e515a',44,0,0,100,0,'Side rule','Descend',185,'edgeRule'],
 ['Transit','A lime station marker runs down a midnight route.','For people who keep a second display in portrait.',
  '0b2127 ebfffc cfff76 60eee3',48,0,0,100,0,'Lime station','Travel',235,'workspaceIcons, route, dial']
]
const glide='cubic-bezier(.25,.9,.32,1)', ease='cubic-bezier(.2,.8,.2,1)'
const rays=svg(repeat(8,n=>`<path transform="rotate(${n*45} 13 13)" stroke-width="1.5" d="M13 1v1.5"/>`),'0 0 26 26','rays')
function gauge(v,ticks=false){
  if(ticks)return svg(repeat(20,n=>`<path opacity="${n<Math.round(v/5)?1:.25}" transform="rotate(${n*18} 12 12)" stroke-width="1.5" d="M12 1.5v3"/>`),'0 0 24 24','dial')
  return svg(`<g transform="rotate(-90 12 12)" stroke-width="2.5"><circle cx="12" cy="12" r="9" pathLength="100" opacity=".22"/><circle cx="12" cy="12" r="9" pathLength="100" stroke-dasharray="${v} 100"/></g>`,'0 0 24 24','dial')
}
function graph(v){
  return svg(`<polyline vector-effect="non-scaling-stroke" points="${v===23?'0,14 4,13 7,9 10,14 14,14 18,2 21,11 24,8 27,13 32,12 36,6 40,12':'0,12 4,12 8,8 13,9 17,6 23,7 26,4 31,7 35,6 40,6'}"/>`,'0 0 40 16','spark','none')
}
function petals(){
  return svg(`<path d="M1 25Q27 11 35 5M19 16L33 16M12 19L14 7" stroke-width="1.3"/>`+
    [[15,9,1],[32,16,.75],[40,4,.5]].map(([x,y,s])=>`<g transform="translate(${x} ${y}) scale(${s})" stroke="none" fill="currentColor">${repeat(5,n=>`<path d="M0-1C-6-5-2-10 0-7C3-10 5-4 0-1" transform="rotate(${n*72})"/>`)}</g>`).join(''),'0 -1 46 28','petals')
}
function workspaces(i,notch){
  const icons=[1,5,7,11].includes(i)
  const slots=spaces.map((name,k)=>{
    const label=(k+1)+' '+name+(k===4?' · Empty':' · Occupied')
    const contents=icons?icon(name):i===6?'<i></i>':i===9?icon('star'):i===2?`<small>${k+1}</small>${name}`:k+1
    const shortcut=icons||i===6||i===9?`<small class="shortcut">${k+1}</small>`:''
    return `${notch&&k===3?'<span class="camera" aria-hidden="true"></span>':''}<button data-w="${k}" title="${label}" aria-label="${label}" aria-pressed="${k===0}">${contents}${shortcut}</button>`
  }).join('')
  return `<div class="slots ${notch?'sleeve':''}" role="group" aria-label="Workspaces"><div class="marker"><div class="shape">${i===9?rays:''}</div>${i===1?'<i class="trail"></i>':''}</div>${slots}</div>`
}
const segments=n=>`<i class="meter" style="--fill:${Math.round(n/12.5)*12.5}%"></i>`
function bar(i,notch=false){
  const layout=Math.floor(i/2), rail=layout===5
  const button=(id,contents,label=id)=>`<button data-panel="${id}" aria-label="${label}" title="${label}" aria-expanded="false">${contents}</button>`
  function reading(id){
    const n=values[id], label=id+' '+n+'%'+(id==='Battery'?' · Charging':id==='Claude'?' · 5-hour limit':'')
    const dial=[7,8,9,11].includes(i)
    const meter=i===3?segments(n):i===5&&['CPU','Memory'].includes(id)?graph(n):''
    return button(id,`<span class="glyph">${dial?gauge(n,i===9):''}${i===9?'':icon(id)}</span>${meter}${i===9?'<small>Claude</small>':''}<span>${n}%</span>${i===8?'<small>5h</small>':''}`,label)
  }
  const clock=button('Clock',rail?'<b>09<br>41</b>':(i===7?icon('wave'):i===6?icon('Clock'):'')+
    (layout===4?'':'<span>Mon 14 Dec</span>')+'<b>09:41</b>','Mon 14 Dec · 09:41')
  const app=button('App',icon('Ghostty')+'<b>Ghostty</b><span>nimble — zsh</span>','Ghostty · nimble — zsh')
  const ws=workspaces(i,notch), system=reading('CPU')+reading('Memory'), battery=reading('Battery'), volume=reading('Volume')
  const zone=(type,items)=>`<div class="zone ${type}">${items}</div>`
  const left=items=>zone('left',items), mid=items=>zone('middle',items), right=items=>zone('right',items)
  const rule='<i class="rule"></i>'
  const groups=[
    left(zone('cap',app)+zone('cap',system))+mid(ws)+right(zone('cap',battery+volume)+zone('cap',clock)),
    left(ws)+mid(app)+right(system+volume+rule+clock),
    left(ws)+mid((i===5?petals():'')+app)+right(system+(i===5?'<i class="pair"></i>':'')+battery+volume+rule+clock),
    left(ws+rule+app)+mid(clock)+right(system+volume),
    mid(ws+rule+clock+rule+reading('Claude')),
    left(ws)+mid(app)+right(system+volume+rule+clock)
  ]
  return `<div class="bar">${groups[layout]}</div>`
}
// Window contents are illustrative. Both views use the same live bar.
function windows(i,k,crop=false){
  if(k===4)return ''
  const win=(title,body,cls)=>`<div class="window ${cls}"><div class="title"><i></i>${title}</div>${body}</div>`
  const cmd='<b>~/dev/nimble</b> &nbsp;'+icon('branch')+' main <strong>&gt;</strong> '
  const fetch=`<div class="fetch"><div class="print">${art(i)}</div><div><b>kai</b>@studio<br><em>─────────────────────</em><br><b>OS</b> &nbsp; &nbsp; ${i<2?'macOS':'Arch Linux'}<br><b>WM</b> &nbsp; &nbsp; Nimble<br><b>Shell</b> &nbsp;zsh 5.9<br><b>Term</b> &nbsp; Ghostty<br><b>Memory</b> 9.8 / 16 GiB<div class="chips">${['#525261','#ed938a','#a5dba9','#f8cd89','#83bffa','#c8a8ec','#92dada','#faf5ee'].map(c=>`<i style="background:${c}"></i>`).join('')}</div></div></div>`
  const term=win('Ghostty &nbsp; / &nbsp; nimble — zsh',`<div class="term">${cmd}fastfetch${fetch}${cmd}git status<br>On branch main<br><em>Your branch is up to date with 'origin/main'.</em><br><br>nothing to commit, working tree clean<br><br>${cmd}<u></u></div>`,'terminal')
  const code=[
    '<em>// Position the Workspace bar</em>',
    '<strong>import</strong> { screen } <strong>from</strong> <b>"./display"</b>','','<strong>export function</strong> <b>bounds</b>(bar: Bar) {',
    '  <strong>const</strong> { width, height } = screen()','  <strong>const</strong> gap = bar.margin','',
    '  <strong>return</strong> {','    x: gap,','    y: height - bar.size - gap,','    width: width - gap * 2,','    height: bar.size,','  }','}'
  ]
  const editor=win('bar.ts &nbsp; — &nbsp; Zed','<div class="editor">'+code.map((l,n)=>`<div><em>${n+1}</em>${l}</div>`).join('')+'</div>','code')
  const music=win('Now playing',`<div class="player"><div class="cover">${art((i+2)%12)}</div><div><b>Low Tide</b><br>Marine Layer<div class="waveform">${repeat(56,n=>`<i style="height:${5+~~(24*Math.abs(Math.sin(n*.36)*Math.cos(n*2)))}px"></i>`)}</div><div class="transport">1:48 ${icon('back')+icon('pause')+icon('next')} 4:12</div></div></div>`,'music')
  const notes=win('Field notes &nbsp; / &nbsp; iA Writer',`<article><b>14 DECEMBER &nbsp; / &nbsp; CAPE TOWN</b><h3>Along the coast</h3><div class="land">${art(i)}</div>The first light reached the harbour just after six. Across the bay, the mountains were still a single fold of blue.<br><br>We followed the shoreline north, keeping the wind at our backs.</article>`,'notes')
  const web=win('Type specimen &nbsp; / &nbsp; Safari','<article><b>01 &nbsp; / &nbsp; TYPE SPECIMEN</b><h3>Geist</h3><div class="sample">Aa</div>ABCDEFGHIJKLMNOPQRSTUVWXYZ<br>abcdefghijklmnopqrstuvwxyz<br>0123456789</article>','web')
  const chat=win('Design studio &nbsp; / &nbsp; Slack','<article><b>STUDIO &nbsp; / &nbsp; MONDAY</b><h3>Design studio</h3>'+['Morning! I’ve uploaded the new prints.','The second one is my favourite.','Can we try it with the smaller type?','Yes, I’ll bring a sample after lunch.'].map((msg,n)=>`<p><b>${['June','Kai','Iris','June'][n]} &nbsp; 09:${22+n*6}</b><br>${msg}</p>`).join('')+'</article>','chat')
  if(crop)return [term,notes,web,chat][k]
  return [term+editor+music,notes+web,web+chat,chat+notes][k]
}
const night={
  Folio:['262522 f5f3ee f5f3ee cfc9bd',100],
  Porcelain:['1b2529 fafcfb fafcfb d4e9e5',70],
  Pinpoint:['222824 f5f6f2 f5f6f2 cddcd1',90],
  Margin:['202127 f2f2f2 f2f2f2 c4c6cf',100]
}
// Palette names follow the wallpaper toggle, including designs with one fixed palette.
const paletteNames=[
  ['Graphite'],['Indigo'],['Ink','Paper'],['Amber'],['Smoke','Frost'],['Plum'],
  ['Slate'],['Sea glass'],['Pine','Chalk'],['Twilight'],['Carbon','Vellum'],['Midnight']
]
const fields={slant:'17°',meterSteps:8,ornament:'blossom',liveInk:'detail',usageTicks:20,route:'detail',edgeRule:'3px'}
const markerSizes=['24 × 24','28 × 26','84 × 28 (72 × 28 on phone)','38 × 30','36 × 28','34 × 28','22 × 6','28 × 28','20 × 2','18 × 18 + rays','44 × 36','36 × 36']
const edges=[
  '1 px ink 19% · 0 1 2 #0004 + 0 8 24 #0003','1 px indigo gradient · 0 5 16 #08072540',
  'None','None','1 px white 40% · 0 4 14 #10212b25','1 px #ffc0ca4a · 0 6 20 #12081444',
  '1 px #ffffff12 · 0 5 14 #0002','1 px #99ffe563 · 0 8 22 #00182066',
  '1 px ink 19% · 0 5 14 #0002','1 px #dbc4ff80 · 0 6 18 #1f083f66','None','None'
]
function spec(d,i,day=false){
  const [name,,,palette,h,m,r,tint,b,marker,move,duration,extra]=d
  const [colors,t]=(!day&&night[name])||[palette,tint]
  const swatches=colors.split(' ').map((hex,k)=>`<span title="${['Base','Ink','Current','Detail'][k]}"><i style="background:#${hex}"></i>#${hex}</span>`).join('')
  const [dark,light=dark]=paletteNames[i]
  const pairing=dark===light?'Dark and light · '+dark:'Dark · '+dark+' / Light · '+light
  const occupancy=[4,6,8].includes(i)?'. See the caption for the current Workspace.':i===9?'. A hollow sun marks an empty Workspace.':i===11?'. Each node belongs to the stop above.':'.'
  const states=i===9?'star / ring':i===6?'6 px dot / dim 4 px dot':'dot / ring'
  const type=i===10?'Geist Mono 12 · Geist 12 · clock 19':i===11?'Geist 13 · readings 12 · clock 19':i===3?'Geist Mono 12 · clock 13':'Geist 13 · clock 14'
  const icons=i===11?'20 px stops · 14 px dials · 22 px app':i===10?'16 px · 22 px app':i===7||i===8?'16 px · 14 px dials':i===9?'14 px stars':i===5?'18 px keys · 16 px':'16 px'
  const additions=extra.split(', ').map(key=>key+' = '+JSON.stringify(fields[key]??true))
  return `<table aria-label="${name} preset"><tbody>${[
    ['Position',i<2?'Top · Left · Right · Outer side':i>=10?'Left · Right · Outer side':'Top · Bottom'],
    ['Size',h+' px · '+m+' px margin · '+r+' px radius'+(i<2?'<br>Black sleeve · '+(h+m)+' px high':'')],
    ['Material',i===0?'#1a1d23 to #121419 · 88% tint · 24 px blur':b?t+'% tint · '+b+' px blur':'Opaque'],
    ['Edge / lift',i===0&&day?edges[i].replace('19%','12%'):edges[i]],
    ['Palette','<div class="swatches">'+swatches+'</div><small>'+pairing+'</small>'],
    ['Type',type+' px · tabular'+(i===8||i===9?'<small>Date in the clock panel</small>':'')],
    ['Icons',icons+' · 1.8 stroke'+([7,8,11].includes(i)?' (dial '+(i===8?'1.4':'1.6')+')':'')],
    ['Markers',marker+' · '+markerSizes[i]+' px<small>Occupied / empty · '+states+occupancy+'</small>'],
    ...(i===3||i===7?[['Readings',i===3?'Amber for every meter':'Mint dials and live values']]:[]),
    ['Feedback',(i===4?'6':'13')+'% wash · 120 ms · press '+(i===5?'2 px down on keys':i>=4&&i<=7?'92% keys, 94% readings':'92%')],
    ['Motion',move+' marker'+(i===1?' and trail':'')+' · '+duration+' ms<br><code>'+(i%2?glide:ease)+'</code>'],
    ['New fields','<code>'+(night[name]?'appearance = "auto"<br>paletteDark = Hex[4]<br>paletteLight = Hex[4]':'palette = Hex[4]')+'<br>'+additions.join('<br>')+'</code>']
  ].map(([key,value])=>`<tr><th>${key}</th><td>${value}</td></tr>`).join('')}</tbody></table>`
}
function design(d,i){
  const [name,pitch,who,colors,h,m,r,t,b,,,duration]=d
  const layout=layouts[i>>1], type=i%2?'Riced':'Minimal', id='codex-'+layout.toLowerCase()+'-'+type.toLowerCase()
  const [base,ink,accent,detail]=colors.split(' ')
  const style=`--base:#${base};--ink:#${ink};--accent:#${accent};--detail:#${detail};--h:${h}px;--m:${m}px;--r:${r}px;--t:${t}%;--blur:${b}px;--duration:${duration}ms;--ease:${i%2?glide:ease};--sky:#${wallpapers[i].split(' ')[2]}`
  const mac=i<2, rail=i>=10
  const crop=(notch)=>`<div class="crop">${art(i)}${bar(i,notch)}${rail?'<div class="tiles" aria-hidden="true">'+windows(i,0,true)+'</div>':''}</div>`
  return `<section class="${layout} ${name}" id="${id}" data-i="${i}" style="${style}">
    <div class="intro"><div><div class="eyebrow">${String(i+1).padStart(2,'0')} &nbsp;/&nbsp; ${layout} <span>${type}</span></div><h2>${name}</h2></div>
    <div class="pitch">${pitch}<p>${who}</p></div></div>
    <div class="examples">
    <div class="study"><div class="caption">Actual size${mac?' · MacBook':''}<span class="state" aria-live="polite">1 &nbsp;Code · Occupied</span></div>
    ${crop(mac)}
    ${mac?'<div class="caption">Without a notch</div>'+crop(false):''}
    <div class="hint">Tap a Workspace to switch or a reading for details.</div></div>
    <div class="context"><div class="caption">Desktop · ${mac?'1512 × 982':'1440 × 900'}<button class="expand" aria-label="Enlarge ${name} desktop">${icon('expand')} Enlarge</button></div>
    <div class="screen"><div class="scene">${art(i)}${bar(i,mac)}<div class="tiles" aria-hidden="true">${windows(i,0)}</div></div></div></div>
    <div class="spec"><div class="caption">Preset</div>${spec(d,i)}</div></div>
  </section>`
}
const main=document.querySelector('main')
main.innerHTML=designs.map(design).join('')
const sections=[...document.querySelectorAll('section')]
document.querySelector('nav').innerHTML=layouts.map((l,i)=>`<a href="#${sections[i*2].id}">${l}</a>`).join('')
const toggle=document.querySelector('.toggle')
toggle.innerHTML=['Dark','Light'].map((t,i)=>`<button aria-label="${t} wallpaper">${icon(i?'sun':'moon')}<span>${t}</span></button>`).join('')
function wallpaper(day){
  document.body.classList.toggle('light',day)
  sections.forEach((section,i)=>{
    const d=designs[i]
    if(!night[d[0]]&&i!==0)return
    const [palette,tint]=(!day&&night[d[0]])||[d[3],d[7]]
    palette.split(' ').forEach((hex,j)=>section.style.setProperty('--'+['base','ink','accent','detail'][j],'#'+hex))
    section.style.setProperty('--t',tint+'%')
    section.querySelector('table').outerHTML=spec(d,i,day)
  })
  ;[...toggle.children].forEach((el,k)=>el.setAttribute('aria-pressed',!!k===day))
}
toggle.onclick=e=>{const b=e.target.closest('button');if(b)wallpaper(b===toggle.lastElementChild)}
wallpaper(location.search.includes('light'))
// Older WebKit versions cannot divide two lengths in calc().
if(!CSS.supports('transform','scale(calc(1px / 1px))')){
  const fit=new ResizeObserver(entries=>entries.forEach(({target,contentRect})=>{
    const scene=target.firstElementChild
    scene.style.transform='scale('+contentRect.width/scene.offsetWidth+')'
  }))
  document.querySelectorAll('.screen').forEach(screen=>fit.observe(screen))
}
function position(track){
  const target=track.querySelector('[aria-pressed=true]'), marker=track.firstElementChild
  const x=target.offsetLeft+(target.offsetWidth-marker.offsetWidth)/2
  const y=target.offsetTop+(target.offsetHeight-marker.offsetHeight)/2
  marker.style.transform='translate('+Math.round(x)+'px,'+Math.round(y)+'px)'
}
const sizing=new ResizeObserver(entries=>entries.forEach(entry=>position(entry.target)))
document.querySelectorAll('.slots').forEach(track=>{position(track);sizing.observe(track)})
// Translation is interruptible in CSS. Shape changes are independent of travel,
// so repeated key presses always start at the marker's current position.
function moveMarker(track){
  const marker=track.firstElementChild, shape=marker.querySelector('.shape')
  if(matchMedia('(prefers-reduced-motion: reduce)').matches)return position(track)
  const from=marker.getBoundingClientRect()
  track.classList.add('moving')
  position(track)
  const travel=marker.getAnimations().find(a=>a.transitionProperty==='transform')
  if(!travel){track.classList.remove('moving');return}
  const settle=()=>{if(!marker.getAnimations().length)track.classList.remove('moving')}
  travel.finished.then(settle,settle)
  const index=Number(track.closest('section').dataset.i)
  const gesture=[
    {scale:['1','.84','1']},
    {scale:['1','1.12 .82','1']},
    null,
    {scale:['1','.7 1','1']},
    {scale:['1','1.04 .93','1']},
    {scale:['1','.86','1'],rotate:['0deg','-5deg','0deg']},
    {scale:['1','1.45 .86','1']},
    {scale:['1','1.18 .81','1']},
    {scale:['1','1.45 1','1']},
    {rotate:['0deg','90deg'],scale:['1','.76','1']},
    {scale:['1','1 .86','1']},
    {scale:['1','.82 1.13','1']}
  ][index]
  const target=track.querySelector('[aria-pressed=true]').getBoundingClientRect()
  const forward=target.left+target.width/2>from.left+from.width/2
  if(index===1){
    const trail=marker.querySelector('.trail')
    trail.classList.toggle('reverse',!forward)
    trail.getAnimations().forEach(animation=>animation.cancel())
    trail.animate({opacity:[0,1,0]},{duration:designs[index][11],easing:glide})
  }
  if(index===8)shape.style.transformOrigin=forward?'left':'right'
  shape.getAnimations().forEach(animation=>animation.cancel())
  if(gesture)shape.animate(gesture,{duration:designs[index][11],easing:index%2?glide:ease})
}
function select(section,k){
  if(section.querySelector('[aria-pressed=true][data-w]').dataset.w===String(k))return
  const [app,title]=apps[k]
  section.querySelectorAll('[data-w]').forEach(el=>el.setAttribute('aria-pressed',Number(el.dataset.w)===k))
  section.querySelectorAll('.slots').forEach(moveMarker)
  section.querySelectorAll('[data-panel=App]').forEach(btn=>{
    btn.classList.toggle('empty',!app)
    btn.innerHTML=app?icon(app)+'<b>'+app+'</b><span>'+title+'</span>':icon('Empty')+'<b>No windows</b>'
    btn.title=app?app+' · '+title:title
    btn.setAttribute('aria-label',btn.title)
  })
  section.querySelector('.state').textContent=(k+1)+'  '+spaces[k]+(k===4?' · Empty':' · Occupied')
  section.querySelectorAll('.tiles').forEach(t=>{
    t.innerHTML=windows(Number(section.dataset.i),k,!!t.closest('.crop'))
    if(!matchMedia('(prefers-reduced-motion: reduce)').matches)t.animate([{opacity:.3,transform:'translateY(5px)'},{opacity:1,transform:'none'}],{duration:180,easing:ease})
  })
}
let trigger=null
function dismiss(focus=false){
  if(!trigger)return
  trigger.setAttribute('aria-expanded','false')
  document.querySelector('.panel')?.remove()
  if(focus)trigger.focus({preventScroll:true})
  trigger=null
}
function openReading(btn){
  trigger=btn
  btn.setAttribute('aria-expanded','true')
  const id=btn.dataset.panel
  const details={
    Clock:['09:41','Monday, 14 December 2026'],
    CPU:['23%','Processor load · 8 cores'],
    Memory:['61%','9.8 of 16 GB in use'],
    Battery:['84%','Charging · Power connected'],
    Volume:['40%','Output · Built-in speakers'],
    Claude:['42%','5-hour limit · Resets in 2 h 10 min'],
    App:btn.classList.contains('empty')?['No windows','This Workspace is empty']:btn.title.split(' · ')
  }
  const [value,label]=details[id]
  const box=document.createElement('aside')
  box.className='panel'
  box.setAttribute('role','dialog')
  box.setAttribute('aria-label',id)
  const section=btn.closest('section'), i=+section.dataset.i
  const current=+section.querySelector('[data-w][aria-pressed=true]').dataset.w
  const workspace=(current+1)+' '+spaces[current]
  const n=values[id], symbol=id==='App'?(btn.classList.contains('empty')?'Empty':value):id
  const track=`<div class="track"><i style="width:${n}%">${i===9?rays:''}</i></div>`
  const meter=!n?'':i===3?segments(n):i===5&&['CPU','Memory'].includes(id)?graph(n):track
  const emblem=i===5?petals():i===7?icon('wave'):i===9?icon('star'):i===1||n&&i===11?'':icon(symbol)
  box.dataset.kind=id
  box.innerHTML=`<div class="heading">${emblem}${id==='App'?'Front app':id}<small>${workspace}</small><button aria-label="Close">${icon('close')}</button></div>
    <div class="result">${n&&[1,7,11].includes(i)?`<div class="glyph">${gauge(n)+icon(symbol)}</div>`:''}<strong>${value}</strong></div>
    <span>${label}</span>${meter}`
  const host=btn.closest('.large')||btn.closest('section')
  host.append(box)
  const rect=btn.getBoundingClientRect(), rail=!!btn.closest('.Rail')
  const x=rail?rect.right+9:rect.left+(rect.width-box.offsetWidth)/2
  const y=rail?rect.top-box.offsetHeight/2+rect.height/2:rect.bottom+10
  box.style.left=Math.min(innerWidth-box.offsetWidth-10,Math.max(10,x))+'px'
  const top=!rail&&y+box.offsetHeight+10>innerHeight?rect.top-box.offsetHeight-10:y
  box.style.top=Math.max(host.classList.contains('large')?8:document.querySelector('header').offsetHeight+4,Math.min(innerHeight-box.offsetHeight-10,top))+'px'
  box.querySelector('button').focus({preventScroll:true})
}
function enlarge(context){
  const big=context.classList.toggle('large')
  const btn=context.querySelector('.expand')
  btn.innerHTML=big?icon('close')+' Close':icon('expand')+' Enlarge'
  btn.setAttribute('aria-label',big?'Close enlarged desktop':'Enlarge desktop')
  if(big){
    for(const sibling of document.querySelectorAll('header,section,.study,.spec')){
      if(!sibling.contains(context))sibling.inert=true
    }
    context.scrollLeft=context.closest('.Rail,.Card,.Strip,.Islands')?0:(context.scrollWidth-context.clientWidth)/2
  }else document.querySelectorAll('[inert]').forEach(el=>el.inert=false)
  btn.focus({preventScroll:true})
}
document.addEventListener('click',e=>{
  const btn=e.target.closest('button'), same=btn===trigger
  if(e.target.closest('.panel')&&!btn)return
  dismiss(!!e.target.closest('.panel'))
  if(!btn||same)return
  if(btn.hasAttribute('data-w'))select(btn.closest('section'),+btn.dataset.w)
  if(btn.dataset.panel)openReading(btn)
  if(btn.classList.contains('expand'))enlarge(btn.closest('.context'))
})
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'){
    if(trigger)dismiss(true)
    else if(document.querySelector('.large'))enlarge(document.querySelector('.large'))
  }
  if(e.key==='Tab'&&trigger)dismiss(true)
  const track=e.target.closest('.slots')
  if(track&&['ArrowRight','ArrowLeft','ArrowUp','ArrowDown'].includes(e.key)){
    e.preventDefault()
    const next=(+e.target.dataset.w+(['ArrowRight','ArrowDown'].includes(e.key)?1:4))%5
    track.querySelector('[data-w="'+next+'"]').focus()
    select(track.closest('section'),next)
  }
})
function highlight(){
  const first=sections.find(s=>s.getBoundingClientRect().bottom>155)
  document.querySelectorAll('nav a').forEach((a,k)=>{
    if(k===(Number(first?.dataset.i)>>1))a.setAttribute('aria-current','location')
    else a.removeAttribute('aria-current')
  })
}
addEventListener('scroll',()=>{dismiss();highlight()},{passive:true})
addEventListener('resize',()=>dismiss())
highlight()
