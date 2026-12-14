const names={overview:'Workspaces overview',cpu:'CPU',memory:'Memory',ai:'AI usage',battery:'Battery',sound:'Sound',clock:'Clock'}
const tag=(s,t='')=>s?`<span class="tag ${t}">${s}</span>`:''
const head=(key,sub='',end='')=>`<div class="head"><div><h4 tabindex="-1">${names[key]}</h4>${sub?`<small>${sub}</small>`:''}</div>${end}</div>`
const track=(n,t='',pace=null)=>`<div class="track ${t}"><i style="width:${n}%"></i>${pace===null?'':`<b title="Even pace · ${pace}% left" style="left:${pace}%"></b>`}</div>`
const tone=n=>n<10?'bad':n<30?'warn':''
const alertBox=s=>`<div role="alert" class="note bad">${s}</div>`
const plans=['Max 5x','Plus','Individual Pro','Pro'], providers=['Claude','Codex','Copilot','Antigravity']
const mark=p=>paths[p]?icon(p):p[0]
function account(i,rows,stale=false,resets='2 resets available',name=i===1?'Work':'Personal'){
  const age=stale?'Checked 22 min ago':'Checked 2 min ago'
  return `<div class="account ${stale?'old':''}"><div class="identity" title="${age}">${mark(providers[i])}<strong>${providers[i]} · ${name}</strong>${tag(plans[i])}${stale?tag('Stale','warn'):''}${i===1?`<small>${resets}</small>`:''}</div>${rows}</div>`
}
function limit(label,n,time,pace,behind=0){
  const [days,hours,mins]=['d','h','min'].map(unit=>Number(time.match(new RegExp('(\\d+) '+unit))?.[1]||0))
  const reset=new Date(Date.UTC(2026,11,14+days,9+hours,41+mins))
  const when=reset.toLocaleString('en-GB',{timeZone:'UTC',day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'})
  return `<div class="limit" role="img" aria-label="${label}: ${n}% left${behind?', '+behind+'% behind pace':''}, resets in ${time}"><span>${label}</span>${track(n,behind?"warn":tone(n),pace)}<b class="${tone(n)}">${n}%</b><span title="Resets ${when}">${time}</span></div>`
}
const waiting='Claude is limiting usage checks, so Nimble is waiting. Next check at 10:52.'
const failures=['Install Claude Code to check limits.','Sign in with Claude Code to check limits.','Claude returned HTTP 500.','The Claude check timed out.','Could not check Claude limits.','Claude returned no limits for this account.','Could not read the Claude usage response.','Codex sign-in was cancelled.','Reconnect Work on the Workspace bar page to check limits.']
function usage(s='',os='macOS'){
  if(s==='empty')return head('ai')+`<p>Add accounts to check on the <button class="link" data-settings>Workspace bar page</button>.${os==='Linux'?' Nimble uses your sign-ins on this computer.':''}</p>`
  const h=head('ai',s.startsWith('stale')?'Checked 22 min ago':s==='wait'?'Checked 12 min ago':s==='error'?'Checked at an unknown time':s==='busy'?'Checked just now':'Checked 2 min ago',`<button data-refresh ${s==='busy'?'disabled':''}>${icon('refresh')}${s==='busy'?'Checking…':'Refresh'}</button>`)
  const labels='<div class="limit caps"><span>Limit</span><span class="pace">Even pace</span><span>Left</span><span>Resets in</span></div>'
  const settingsLink='<button class="link" data-settings>Workspace bar page</button>'
  if(s==='staleClaude')return h+labels+account(0,limit('Session 5 h',42,'42 min',14),true)
  if(s==='critical'||s==='warning')return h+labels+account(0,limit('Session 5 h',s==='critical'?7:24,'42 min',14))
  if(s==='stale')return h+account(3,limit('Gemini 3 Pro',90,'3 h 12 min',64)+'<p>Last reading 22 min ago.</p>',true)
  if(s==='signin')return h+account(0,tag('Needs sign-in','warn')+'<p>No reading. '+failures[1]+'</p><button data-settings>Open Workspace bar page ↗</button>')
  if(s==='error')return h+account(1,'No reading. '+failures[8].replace('Workspace bar page',settingsLink),false,'No resets','alex@…')+alertBox(failures[7])
  if(s==='wait')return h+labels+account(0,limit('Session 5 h',26,'42 min',14)+`<div class="note warn">${waiting}</div>`,true)
  if(s==='busy')return h+labels+account(0,limit('Session 5 h',7,'42 min',14)+limit('Weekly · OAuth apps',0,'now',0))
  return h+'<div class="closest">Closest · Claude 5 h · 58% left · resets 11:51</div>'+labels+account(0,limit('Session 5 h',58,'2 h 10 min',70,12)+
    `<div class="note warn">${icon('Clock')}<span><strong>12% behind pace</strong><br>Runs out at 11:20, 31 min before the 11:51 reset.</span></div>`+
    limit('Weekly',72,'3 d 4 h',45)+limit('Weekly · Sonnet',90,'3 d 4 h',45))+
    account(3,'<small>Gemini models</small>'+limit('Gemini 3 Pro',90,'3 h 12 min',64)+'<small>Claude models</small>'+limit('Claude Sonnet',76,'3 h 12 min',64),true)+
    account(1,limit('Session 5 h',100,'4 h 48 min',96)+limit('Weekly',81,'5 d 2 h',73))+
    account(2,limit('Premium interactions',94,'17 d',55)+'<div class="unlimited">Completions · Unlimited</div>')
}
const samples=[12,18,16,13,24,28,22,14,32,71,48,26,31,19,13,14,26,17,34,23,41,57,36,23,17,14,17,27,21,23]
const memory=[8,8.1,8.2,8.1,8.3,8.4,8.6,8.7,8.6,8.9,9.1,9,9.3,9.2,9.6,9.5,9.6,9.4,9.3,9.7,10,10.2,10.6,10.4,10,9.8,9.6,9.7,9.8,9.8]
function historyChart(mem,cpu){
  const data=mem?memory:[...samples.slice(0,-1),cpu], unit=mem?' GB':'%', max=mem?16:100
  const avg=Math.round(data.reduce((a,b)=>a+b)/30), y=v=>72-72*v/max
  const line=data.map((v,i)=>i*10+','+y(v)).join(' ')
  return `<div class="chart" data-mem="${mem}" data-last="${data[29]}" role="slider" tabindex="0" aria-label="${mem?'Memory':'CPU'} history" aria-valuemin="0" aria-valuemax="29" aria-valuenow="29" aria-valuetext="0 s ago: ${data[29]+unit}">
    <div class="between"><span>${max+unit}</span><output></output><span>peak ${Math.max(...data)+unit}</span></div>
    ${svg(`<path d="M0 0H290${mem?'':'M0 36H290'}" opacity=".22"/>${mem?'':`<path d="M0 ${y(avg)}H290" stroke-dasharray="3 5" stroke="var(--ink)" opacity=".6"/>`}
    <polygon points="0,72 ${line} 290,72" fill="currentColor" stroke="none" opacity=".14"/><polyline points="${line}"/><circle cx="290" cy="${y(data[29])}" r="3.5" fill="var(--accent)" stroke="var(--base)"/>`,'0 0 290 72','plot','none')}
    <i class="needle"></i><div class="between"><span>1 min ago</span>${mem?'':'<span>average '+avg+'%</span>'}<span>now</span></div></div>`
}
const tile=(name,i)=>`<span class="tile t${i%6}" title="${name}">${name.split(' ').map(w=>w[0]).join('').slice(0,2)}</span>`
function system(mem,os,s,cpu=23){
  const mac=os==='macOS',win=os==='Windows', key=mem?'memory':'cpu'
  const monitor=mac?'Activity Monitor':win?'Task Manager':'System Monitor'
  const title=head(key,mem?'Used out of installed':'Last minute, every 2 s',s?(mem&&mac?tag('Pressure unavailable'):''):mem?(mac?tag('Normal pressure','ok'):''):cpu>=90?tag('Very high load','bad'):cpu>=70?tag('High load','warn'):tag('Normal load','ok'))
  const rank=mem?'Top apps by memory':'Top apps by CPU'
  if(s&&s!=='minimal')return title+`<div class="hero">—<small>${mem?'Installed memory unavailable':'Per-core load'}</small></div>${mem&&mac?'Swap &nbsp; —':''}<div class="vacant">No samples yet</div><h5>${rank}</h5>${s==='idle'?mem?'No apps using memory':'No active apps':mem?'Measuring app memory…':'Measuring app CPU use…'}`
  const vals=mem?[2.4,1.6,1.2,.9,.7,.6,.5,.3,.2,.1]:[8.1,4.3,3.4,2.1,1.6,1.1,.9,.6,.4,.2]
  const list=['Safari','Zed','Ghostty','Slack','Music','WindowServer','Finder','Nimble','Mail','iA Writer']
  if(!mac)list.splice(5,2,win?'Desktop Window Manager':'Wayland',win?'Explorer':'Files')
  const rows=list.map((name,i)=>`<div class="rank"><small>${i+1}</small>${tile(name,i)}<span>${name}</span>${track(vals[i]/vals[0]*100)}<b>${vals[i].toFixed(1)}${mem?' GB':'%'}</b></div>`).join('')
  const cores=[69,25,16,18,11,15,13,17]
  const bars=(a,b)=>cores.slice(a,b).map((n,i)=>`<div title="Core ${i+a+1}: ${n}%" aria-label="Core ${i+a+1}: ${n}%">${track(n,n>60?'warn':'')}</div>`).join('')
  const amounts=[6.2,2.2,1.4,3.1]
  const details=mem?`<div class="hero">9.8 GB<small>of 16 GB</small></div>
    ${s==="minimal"?"":`<div class="between"><span>${win?'Page file':'Swap'}</span>0.4 of 2 GB</div>`}
    ${mac?`<div class="stack">${amounts.map((v,i)=>`<i class="t${i}" style="width:${v/16*100}%"></i>`).join('')}</div>
    <div class="breakdown">${['Apps','Wired','Compressed','Cached files'].map((n,i)=>`<div class="t${i}">${n}<b>${amounts[i]} GB</b></div>`).join('')}</div>`:track(61)}${historyChart(true)}`:
    `<div class="hero">${cpu}%<small>8 cores${mac?'<br>4 performance · 4 efficiency':''}</small></div>${historyChart(false,cpu)}
    <div class="cores">${mac?`<div>Performance${bars(0,4)}</div><div>Efficiency${bars(4,8)}</div>`:`<div>Per-core load${bars(0,8)}</div>`}</div>`
  return title+details+`<h5>${rank}</h5>${rows}`+(s==="minimal"?"":`<button class="foot" data-monitor="${monitor}">Open ${monitor} ↗</button>`)
}
const power=['Charging · about 1 h 20 min until full','Charging · estimating time','On battery · about 5 h 20 min left','On battery · estimating time','Fully charged','On power · not charging','Charging','On battery','Plugged in · not charging']
function battery(os,s,awake){
  if(s==='none')return head('battery','Battery')+'<div class="vacant">No battery</div>'
  const mac=os==='macOS',low=s==='low',v=low?14:84
  const data=[65,55,51,42,35,29,18,13,24,39,58,71,90,100,0,0,88,78,64,52,39,48,69,v]
  return head('battery',low?'Battery':'Power adapter',tag(low?'Low battery':'Charging',low?'bad':'ok'))+
    `<div class="power"><div class="hero ${low?'bad':'ok'}">${v}%</div>${power[low?mac?3:7:mac?0:6]}${track(v,low?'bad':'ok')}</div>
    <h5>Last 12 hours</h5><div class="hist">${data.map((n,i)=>`<i title="${n?n+'%':'No data'}" style="height:${n||3}%" class="${!n?'missing':n<=20?'bad':n>data[i-1]&&i!==16?'ok':''}"></i>`).join('')}</div><div class="between"><small>12 h ago</small><small>6 h</small><small>Now</small></div>
    <div class="key"><span class="ok">Charging</span><span>On battery</span></div>
    <h5>Health</h5><div class="health"><div>Maximum capacity ${track(96)}<b>96%</b></div><div>Cycle count<b>128</b></div>${mac?`<div>Condition<b>${low?'Service recommended':'Normal'}</b></div>`:''}${os!=='Windows'?'<div>Temperature<b>31 °C</b></div>':''}</div>
    ${awake?`<div class="note warn">${icon('cup')}<div>Keeping the display awake for 30 min${mac?'<small>⌥⇧K stops</small>':''}</div></div>`:''}`
}
const soundErrors=['There is no default sound output.','The default sound output has changed.','This output has no volume control.','Could not change volume for this output.','The sound service refused the request.']
const outputs=['Studio Headphones','Studio Display','MacBook Pro Speakers','USB Audio']
function sound(s='',v=40,m=false,o=0){
  const none=s==='none',locked=o===3||s==='error'
  return head('sound',none?'No sound output':s==='error'?'Output name unavailable':outputs[o])+
    (none?'':`<div class="slider"><button title="${m?'Unmute':'Mute'}" data-mute ${locked?'disabled':''}>${icon(m?'mute':'Volume')}</button><input aria-label="Volume" type="range" min="0" max="100" value="${v}" style="--v:${v}%" class="${m?'dim':''}" ${locked?'disabled':''}><b>${v}%</b></div>`)+
    (none||locked?alertBox(soundErrors[none?0:2]):'')+(s?'':`<h5>Output</h5>${outputs.map((n,i)=>`<button data-output="${i}" aria-pressed="${o===i}">${icon(['headphones','display','laptop','speaker'][i])}${n}${i===o?icon('check'):''}</button>`).join('')}${locked?'<small>Set the volume on the device itself.</small>':''}`)
}
function calendar(offset=0){
  const month=new Date(2026,11+offset,1)
  const start=1-(month.getDay()+6)%7
  const cell=n=>new Date(2026,11+offset,start+n)
  function week(i){
    const thu=cell(i+3)
    return Math.ceil(((Date.UTC(thu.getFullYear(),thu.getMonth(),thu.getDate())-Date.UTC(thu.getFullYear(),0,1))/86400000+1)/7)
  }
  return `<h4 tabindex="-1" class="sr">Clock</h4><div class="hero">09:41<small>Monday 14 December<br>Week 51</small></div>
    <div class="month" data-offset="${offset}"><strong>${month.toLocaleDateString('en-GB',{month:'long',year:'numeric'})}</strong><button data-page="0" ${!offset?'disabled':''}>Today</button><button data-page="-1" aria-label="Previous month">${icon('prev')}</button><button data-page="1" aria-label="Next month">${icon('forward')}</button></div>
    <div class="days">${'Wk Mo Tu We Th Fr Sa Su'.split(' ').map(s=>`<small>${s}</small>`).join('')}${repeat(42,i=>{
      const d=cell(i)
      return (i%7?'':`<small>${week(i)}</small>`)+`<span class="${d.getTime()===new Date(2026,11,14).getTime()?'today':d.getMonth()!==month.getMonth()?'dim':''}">${d.getDate()}</span>`
    })}</div>`
}
const layouts=['Tiles','Accordion','Scrolling','Zones']
const rects=[[[0,0,55,100],[56,0,44,65],[56,67,44,33]],[[0,0,18,100],[19,0,18,100],[38,0,62,100]],[[0,0,32,100],[34,0,32,100],[68,0,32,100]],[[0,0,100,45],[0,47,49,53],[51,47,49,53]]]
function mini(i){
  return `<span class="mini">${rects[i].map(([x,y,w,h])=>`<i style="transform:translate(${x*.22}px,${y*.16}px) scale(${w/100},${h/100})"></i>`).join('')}</span>`
}
const wins=[['Ghostty','Zed','Music'],['iA Writer','Safari'],['Safari','Slack'],['Slack','iA Writer'],[]]
function overview(t,s){
  if(s&&s!=='overflow')return head('overview')+`<div class="vacant">${s==='loading'?'Loading Workspaces…':'No Workspaces'}</div>`
  const {current:c,mac,layout:l,os}=t
  const card=i=>{
    const count=wins[i]?.length||0
    const shape=count===3?rects[t.overrides[i]??0]:[[0,0,58,100],[60,0,40,100]]
    return `<button data-card="${i}" aria-current="${c===i}"><div class="thumb">${(wins[i]||[]).map((app,j)=>{
      const [x,y,w,h]=shape[j]
      return `<span style="left:${x}%;top:${y}%;width:${w}%;height:${h}%">${tile(app,['Safari','Zed','Ghostty','Slack','Music','iA Writer'].indexOf(app))}</span>`
    }).join('')}</div><div class="between"><strong>${spaces[i]||i+1}</strong><kbd>${os==='macOS'?'⌥':'Alt+'}${i+1}</kbd></div><div class="between">${count} windows ${c===i?tag('Current'):i===t.other?tag('Showing'):''}${!count?tag('Empty'):''}</div></button>`
  }
  const row=(title,ids)=>`<h5>${title}</h5><div class="cards">${ids.map(card).join('')}</div>`
  const extra=s==='overflow'?[5,6,7,8,9,10,11,12]:[]
  const a=mac?'MacBook Pro':'Studio Display', b=mac?'Studio Display':'MacBook Pro'
  const first=[0,1,2,3,4].filter(k=>k!==t.other&&k!==4||k===c)
  return `<div class="overviewTop">${head('overview',l===3?'Zones · Studio':layouts[l])}<div class="picker" role="group" aria-label="Layout for ${spaces[c]}">${layouts.map((x,k)=>`<button data-layout="${k}" aria-pressed="${l===k}">${mini(k)}${x}</button>`).join('')}</div></div>${t.custom?'<button data-layout="-1" class="link reset">Use default layout</button>':''}${row(a,first.concat(extra))}${row(b,[0,1,2,3,4].filter(k=>!first.includes(k)))}`
}
function panel(t,key,s='',sheet=false){
  const body=()=>({overview:()=>overview(t,s),cpu:()=>system(false,t.os,s,t.cpu),memory:()=>system(true,t.os,s),ai:()=>usage(s,t.os),battery:()=>battery(t.os,s,t.awake),sound:()=>sound(s,t.volume,t.muted,t.output),clock:()=>s?'Clock unavailable':calendar()})[key]()
  return `<div class="panel ${key}" data-kind="${key}" data-state="${s}" ${sheet?'id="codex-'+t.name.toLowerCase()+'-'+key+'"':''} aria-label="${names[key]}">${body()}</div>`
}
