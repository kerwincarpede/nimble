let popup, trigger, pinned=false, hoverTimer, exitTimer
const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches
function animate(el,frames,duration=160,easing='ease-out'){
  if(el&&!reduced())el.animate(frames,{duration,easing})
}
function closePanel(focus=false){
  clearTimeout(hoverTimer)
  clearTimeout(exitTimer)
  if(!popup)return
  trigger.setAttribute('aria-expanded','false')
  $('[data-dismiss]',sectionOf(popup))?.remove()
  popup.remove()
  if(focus)trigger.focus({preventScroll:true})
  popup=trigger=null
  pinned=false
}
function place(){
  if(!popup)return
  const scene=popup.closest('.scene'),bar=trigger.closest('.bar')
  const edge=edges.find(x=>bar?.classList.contains(x))||'Top'
  const parent=scene?.getBoundingClientRect()||{left:0,top:0,width:innerWidth,height:innerHeight}
  const scale=scene?parent.width/scene.offsetWidth:1
  const dismiss=$('[data-dismiss]',sectionOf(popup))
  const top=scene?(scene.classList.contains('mac')&&edge!=='Top'?42:10):$('header').offsetHeight+(dismiss?44:6)
  const W=parent.width/scale,H=parent.height/scale
  const r=trigger.getBoundingClientRect(),bounds=bar?.getBoundingClientRect()||r
  const x=(r.left-parent.left)/scale,y=(r.top-parent.top)/scale
  popup.style.maxWidth=W-20+'px'
  popup.style.maxHeight=H-top-10+'px'
  const w=popup.offsetWidth,h=popup.offsetHeight,side=vertical(edge)
  let left=side?(edge==='Left'?(bounds.right-parent.left)/scale+6:(bounds.left-parent.left)/scale-w-6):
    (bar?.classList.contains('notched')?W/2:x+r.width/scale/2)-w/2
  let up=side?y:edge==='Bottom'?(bounds.top-parent.top)/scale-h-6:(bounds.bottom-parent.top)/scale+6
  if(dismiss&&!side&&edge!=='Bottom')up+=39
  if(!scene&&!side&&up+h>H&&r.top-h>top)up=r.top-h-6
  if(!scene&&popup.matches('.overview'))popup.style.width='720px'
  popup.style.left=Math.max(10,Math.min(W-10-w,left))+'px'
  popup.style.top=Math.max(top,Math.min(H-10-h,up))+'px'
  if(dismiss){
    dismiss.style.top=popup.offsetTop-39+'px'
    dismiss.style.left=popup.offsetLeft+w-dismiss.offsetWidth+'px'
    const area=dismiss.getBoundingClientRect()
    dismiss.classList.toggle('shade',area.bottom>bounds.top&&area.top<bounds.bottom)
  }
  popup.style.transformOrigin=side?(edge==='Left'?'left top':'right top'):edge==='Bottom'?'center bottom':'center top'
}
function focusPanel(shortcut){
  const target=shortcut?'[data-layout][aria-pressed=true]':popup.matches('.sound')?'input:not(:disabled),[data-output]':'h4'
  $(target,popup)?.focus({preventScroll:true})
}
function openPanel(btn,pin=false,shortcut=false){
  if(trigger===btn){
    if(pin&&pinned&&!shortcut)return closePanel(true)
    if(pin){pinned=true;focusPanel(shortcut)}
    return
  }
  closePanel()
  trigger=btn;pinned=pin
  const t=themeOf(btn),section=sectionOf(btn),scene=btn.closest('.scene')
  const key=btn.dataset.open||'overview'
  const host=scene&&!narrowView()?scene:section
  host.insertAdjacentHTML('beforeend',panel(t,key,btn.closest('.overflow')?'overflow':btn.dataset.sample||''))
  popup=host.lastElementChild
  popup.classList.add('popup')
  popup.setAttribute('role','dialog')
  if(!popup.closest('.scene')&&narrowView())host.insertAdjacentHTML('beforeend','<button data-dismiss>Close ×</button>')
  btn.setAttribute('aria-expanded','true')
  $('.liveNotice',section)?.remove()
  place()
  animate(popup,[{opacity:0,transform:t.i===2?'none':'scale(.96)'},{opacity:1,transform:'none'}],t.d,tokens(t).ease)
  if(pin)focusPanel(shortcut)
  if(key==='ai'&&!t.checked&&!btn.dataset.sample){
    // The stale sample is due. Replay one local check and retain its last good values.
    t.checked=true
    const refresh=$('[data-refresh]',popup)
    if(refresh)refresh.click()
  }
}
function refreshBars(section,t){
  for(const b of $$('.bar',section)){
    const edge=edges.find(e=>b.classList.contains(e))
    b.outerHTML=bar(t,edge,!!b.closest('.mac'))
  }
  $('.current',section).textContent=(t.current+1)+'　'+spaces[t.current]
  align(section)
}
function switchTo(section,k){
  const t=themeOf(section)
  closePanel()
  if(!spaces[k]){
    const overflow=$('.overflow',section)
    overflow.outerHTML=slots({...t,current:k},false,false,true,true)
    position($('.overflow',section))
    return
  }
  if(k===t.current)return
  $('.scene .barError',section)?.remove()
  $('.liveNotice',section)?.remove()
  if(k===t.other)t.other=t.current
  t.current=k
  t.custom=k in t.overrides
  t.layout=t.overrides[k]??0
  for(const track of $$('.slots:not(.overflow)',section)){
    const temp=document.createElement('div')
    temp.innerHTML=slots(t,!!track.closest('.rail'),track.classList.contains('split'),!!track.closest('.narrow'))
    const marker=$('.marker',track)
    track.classList.add('moving')
    $$('[data-w]',track).forEach((b,i)=>{
      const source=$$('[data-w]',temp)[i]
      b.className=source.className;b.title=source.title
      b.setAttribute('aria-pressed',source.getAttribute('aria-pressed'))
    })
    position(track)
    const gesture=[{opacity:[.8,1]}, {scale:['1','1.06 .92','1']},{rotate:['0deg','90deg'],scale:['1','.76','1']},{scale:['1','.82 1.13','1']}][t.index]
    animate(marker.firstElementChild,gesture,t.d,tokens(t).ease)
    if(track.matches('.split'))animate(track,{boxShadow:['inset 0 -2px transparent','inset 0 -2px var(--detail)','inset 0 -2px transparent']},t.d)
  }
  $$('.front',section).forEach(f=>{
    const name=apps[k][0]
    f.title=name||''
    f.innerHTML=name?icon(name)+(f.closest('.rail,.narrow')?'':name):''
  })
  $('.overflow',section).outerHTML=slots(t,false,false,true,true)
  position($('.overflow',section))
  const tiles=$('.scene .tiles',section)
  tiles.innerHTML=windows(t.i,k)
  $$('.side .tiles',section).forEach(x=>x.innerHTML=windows(t.i,k,true))
  animate(tiles,{opacity:[.25,1]},t.d)
  $('.current',section).textContent=(k+1)+'　'+spaces[k]
  $('.sheet .overview',section).outerHTML=panel(t,'overview','',true)
}
function setOption(btn,section,t){
  closePanel()
  const key=btn.dataset.set,i=+btn.dataset.value
  t[key]=({edge:edges,os:systems,mode:modes})[key]?.[i]??!!i
  $$('[data-set="'+key+'"]',section).forEach(b=>b.setAttribute('aria-pressed',+b.dataset.value===i))
  applyTheme(section,t)
  if(key==='os'||key==='mac')$('.sheet',section).innerHTML=sheet(t)
  if(key==='mac'||key==='edge'){
    $('.screen',section).innerHTML=desktop(t)
    $('[data-bare]',section).textContent='Show wallpaper'
  }
  refreshBars(section,t)
  $('.spec>div',section).innerHTML=spec(t)
}
function updateSound(section,t,p){
  const state=p.dataset.state
  for(const el of $$('.sound',section)){
    if(el.dataset.state===state)el.innerHTML=sound(state,t.volume,t.muted,t.output)
  }
  for(const b of $$('.bar [data-open=sound]',section)){
    b.innerHTML=icon(t.muted?'mute':'Volume')+'<span>'+t.volume+'%</span>'
    b.title='Volume: '+t.volume+'%'+(t.muted?' · Muted':'')
    b.setAttribute('aria-label',b.title)
  }
  place()
}
function replay(parent,k){
  const n=$('.notice',parent)
  const i=k??((+(n.dataset.index||[3,1,2][+n.classList[1][1]])+1)%4)
  n.dataset.index=i
  if(n.matches('.n2')){
    $('i',n).style.transform=`translateX(${i*100}%)`
    $$('span.selected',n).forEach(x=>x.classList.remove('selected'))
    n.children[i+1].classList.add('selected')
  }else{
    const temp=document.createElement('div')
    temp.innerHTML=mini(i)
    $$('i',n).forEach((x,j)=>x.style.transform=$$('i',temp)[j].style.transform)
    n.lastChild.textContent=layouts[i]+(i===3?' · Studio':'')
  }
}
function layoutChange(b,t,section,p){
  const old=t.layout,v=+b.dataset.layout
  t.custom=v!==-1;t.layout=t.custom?v:0
  if(t.custom)t.overrides[t.current]=v
  else delete t.overrides[t.current]
  const live=p===popup
  closePanel(live)
  $('.sheet .overview',section).outerHTML=panel(t,'overview','',true)
  if(!live)return
  const scene=$('.scene',section)
  if(vertical(t.edge))return
  const div=document.createElement('div')
  div.className='liveNotice'
  div.innerHTML=notice(0,old);scene.append(div)
  if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,'.liveNotice')
  div.getBoundingClientRect()
  replay(div,t.layout)
  setTimeout(()=>div.remove(),1200)
}
document.addEventListener('click',e=>{
  const b=e.target.closest('button'),p=e.target.closest('.panel')
  if(b?.hasAttribute('data-dismiss'))return closePanel(true)
  if(!popup?.contains(e.target)&&trigger!==b)closePanel()
  if(!b||!sectionOf(b))return
  const section=sectionOf(b),t=themeOf(b),a=b.dataset
  if(a.set)return setOption(b,section,t)
  if('zoom'in a||a.zone){
    const screen=$('.screen',section)
    screen.classList.toggle('fit',!a.zone&&!screen.matches('.fit'))
    $('[data-zoom]',section).textContent=screen.matches('.fit')?'Actual size':'Fit desktop'
    fit(screen)
    if(a.zone)frame(screen,a.zone)
  }
  if('expand'in a){
    const expand=b.textContent==='Expand all'
    $$('.fold',section).forEach(x=>x.open=expand)
    b.textContent=expand?'Collapse all':'Expand all'
  }
  if('run'in a||'notice'in a||'error'in a||'roll'in a)previewState(section,t,a)
  if('bare' in a){
    const bare=$('.scene',section).classList.toggle('bare')
    b.textContent=bare?'Show windows':'Show wallpaper'
  }
  if('w' in a&&+a.w!==t.current)return switchTo(section,+a.w)
  if(a.open||'w' in a||'more' in a)return openPanel(b,true)
  if('cup'in a||'awake'in a){
    t.awake='awake'in a?!t.awake:false
    refreshBars(section,t)
    $('.sheet .battery',section).outerHTML=panel(t,'battery','',true)
  }
  if('page'in a){
    const offset=+$('.month',p).dataset.offset
    p.innerHTML=calendar(+a.page?offset+(+a.page):0)
    $('[data-page="'+a.page+'"]',p).focus({preventScroll:true})
  }
  if('refresh'in a){
    b.disabled=true;b.lastChild.textContent='Checking…'
    setTimeout(()=>{b.disabled=false;b.lastChild.textContent='Refresh';$('.head small',p).textContent='Checked just now'},950)
  }
  if('mute'in a||'output'in a){
    if('mute'in a)t.muted=!t.muted
    else t.output=+a.output
    updateSound(section,t,p)
    $('input:not(:disabled),[aria-pressed=true]',p)?.focus({preventScroll:true})
  }
  if('card'in a)return switchTo(section,+a.card)
  if('layout'in a)return layoutChange(b,t,section,p)
  if(a.monitor)animate(b,{opacity:[.45,1]})
  if('settings'in a){
    closePanel()
    const s=$('.settings',section)||$('.settings')
    s.closest('.fold').open=true;s.scrollIntoView({block:'center'})
  }
  if('remove'in a){
    const d=b.parentElement
    d.hidden=true;d.previousElementSibling.hidden=true
    d.insertAdjacentHTML('afterend','<button data-undo>Work removed · Undo</button>')
  }
  if('undo'in a){b.previousElementSibling.hidden=false;b.previousElementSibling.previousElementSibling.hidden=false;b.remove()}
  if('connect'in a)b.textContent='Connected · Sample'
  if('details'in a)b.outerHTML='<small>Writing · Layout incomplete</small>'
  if('replay'in a)replay(b.parentElement)
})
document.addEventListener('input',e=>{
  const el=e.target
  if(!el.matches('input[type=range]'))return
  const section=sectionOf(el),t=themeOf(el)
  t.volume=+el.value
  $$('.sound input',section).forEach(x=>{x.value=t.volume;x.style.setProperty('--v',x.value+'%');x.nextElementSibling.textContent=x.value+'%'})
  $$('.bar [data-open=sound]',section).forEach(b=>{$('span',b).textContent=t.volume+'%';b.title='Volume: '+t.volume+'%';b.setAttribute('aria-label',b.title)})
})
function inspect(chart,i){
  const mem=chart.dataset.mem==='true',n=Math.max(0,Math.min(29,i))
  const text=(29-n)*2+' s ago: '+(mem?memory[n]+' GB':(n===29?chart.dataset.last:samples[n])+'%')
  $('output',chart).textContent=text
  chart.setAttribute('aria-valuenow',n)
  chart.setAttribute('aria-valuetext',text)
  $('.needle',chart).style.left=n/29*100+'%'
}
document.addEventListener('pointermove',e=>{
  const chart=e.target.closest('.chart')
  if(chart){
    const r=chart.getBoundingClientRect()
    inspect(chart,Math.round((e.clientX-r.left)/r.width*29))
  }
})
document.addEventListener('focusin',e=>{if(e.target.matches('.chart'))inspect(e.target,29)})
document.addEventListener('pointerover',e=>{
  if(pinned||e.pointerType!=='mouse')return
  const b=e.target.closest('[data-open]')
  if(b||e.target.closest('.popup'))clearTimeout(exitTimer)
  if(!b||b===trigger||b.contains(e.relatedTarget))return
  clearTimeout(hoverTimer)
  hoverTimer=setTimeout(()=>{if(b.isConnected)openPanel(b)},popup?60:140)
})
document.addEventListener('pointerout',e=>{
  const p=e.target.closest('[data-open],.popup')
  if(pinned||!p||p.contains(e.relatedTarget))return
  clearTimeout(hoverTimer);clearTimeout(exitTimer)
  exitTimer=setTimeout(()=>closePanel(),280)
})
document.addEventListener('keydown',e=>{
  if(e.key==='Escape')return closePanel(true)
  const b=e.target
  const section=b.closest('section[data-theme]')||$$('section[data-theme]').find(s=>s.getBoundingClientRect().bottom>100)
  if(e.altKey&&['KeyB','KeyT'].includes(e.code)&&section){
    const key=$('.scene [data-w][aria-pressed=true]',section)
    if(e.code==='KeyB'){e.preventDefault();key.focus()}
    else if(e.shiftKey){e.preventDefault();key.focus();openPanel(key,true,true)}
    return
  }
  if(!['Home','End','ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return
  const delta=['ArrowLeft','ArrowUp'].includes(e.key)?-1:1
  const index=(i,n)=>e.key==='Home'?0:e.key==='End'?n-1:(i+delta+n)%n
  const group=b.closest('.slots,.cards,.picker,.chart')
  if(!group)return
  e.preventDefault()
  if(group.matches('.chart'))return inspect(group,index(+group.getAttribute('aria-valuenow'),30))
  const children=$$('button',group)
  if(!group.matches('.slots')&&['ArrowUp','ArrowDown'].includes(e.key)){
    const rows=$$('.picker,.cards',group.closest('.overview'))
    const row=rows[index(rows.indexOf(group),rows.length)]
    return row.children[Math.min(row.children.length-1,children.indexOf(b))].focus()
  }
  children[index(children.indexOf(b),children.length)].focus()
})
addEventListener('resize',()=>requestAnimationFrame(place))
addEventListener('scroll',()=>{if(popup&&!popup.closest('.scene'))closePanel()},{passive:true})
// The preview controls are outside the bar. A rail uses its top counterpart
// for the two transient views that never appear on the side.
function previewState(section,t,a){
  if(vertical(t.edge)&&('run'in a||'notice'in a))$('.toolbar [data-set=edge][data-value="0"]',section).click()
  const scene=$('.scene',section),track=$('.slots',scene)
  $('.liveNotice',scene)?.remove()
  if('roll'in a){
    if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,'[data-open=cpu]')
    t.cpu=({23:76,76:93,93:23})[t.cpu??23]
    const old=$('.scene [data-open=cpu]',section).title.split(' ')[1]
    $$('.bar [data-open=cpu]',section).forEach(b=>{
      const value=b.lastElementChild
      b.title='CPU: '+t.cpu+'%'
      b.setAttribute('aria-label',b.title)
      value.innerHTML=`<span class="digits"><span>${old}</span><span>${t.cpu}%</span></span>`
      animate(value.firstElementChild,{transform:['translateY(0)','translateY(-50%)']},t.d)
      if(t.i===11) $('.dial',b).outerHTML=gauge(t.cpu)
    })
    $('.sheet .cpu',section).outerHTML=panel(t,'cpu','',true)
    return
  }
  if('error'in a){
    const old=$('.barError',scene)
    if(old){old.remove();return}
    $('.start',scene).insertAdjacentHTML('afterbegin',`<div class="barError">${barError(errors[2],vertical(t.edge))}</div>`)
    if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,'.barError')
    return
  }
  if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,a.run==='quick'?'.slots':'.bar')
  if(a.run==='quick'){
    animate(track,{boxShadow:['inset 0 0 0 2px var(--accent)','inset 0 0 0 2px transparent']},280)
    return
  }
  const div=document.createElement('div')
  const notch=t.mac&&t.edge==='Top'
  div.className='liveNotice '+(notch&&t.i!==9?'hang':t.m?'stem':'slab')
  scene.append(div)
  if('notice'in a){
    const kind=+a.notice
    if(kind===1){
      div.classList.add('replace')
      track.append(div)
      if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,'.replace')
    }
    div.innerHTML=notice(kind,t.layout)
    div.getBoundingClientRect()
    replay(div,(t.layout+1)%4)
    if(scene.parentNode.matches('.zoomed')&&kind!==1)frame(scene.parentNode,'.liveNotice')
    setTimeout(()=>div.remove(),1200)
    return
  }
  const issue=a.run==='problem'
  if(notch&&t.i!==9&&!narrowView())div.classList.add('sleeve')
  div.innerHTML=bench(0)
  if(scene.parentNode.matches('.zoomed'))frame(scene.parentNode,'.liveNotice')
  animate(div.firstChild,{opacity:[0,1],clipPath:['inset(0 0 100%)','inset(0)']},t.d)
  ;[1,2,4,issue?7:11].forEach((step,n)=>setTimeout(()=>{
    if(!div.isConnected)return
    div.innerHTML=bench(step)
    if(n===3)setTimeout(()=>{
      if(div.matches(':hover'))div.addEventListener('pointerleave',()=>div.remove(),{once:true})
      else div.remove()
    },issue?4200:1550)
  },(n+1)*520))
}
function centreCrops(){
  $$('.crop.Top,.crop.Bottom').forEach(el=>{
    const pill=$('.bar',el)
    const showStart=el.closest('.Solstice')&&el.clientWidth<500&&!pill.matches('.notched')
    el.scrollLeft=showStart?pill.offsetLeft-6:(el.scrollWidth-el.clientWidth)/2
  })
}
centreCrops()
document.fonts.ready.then(()=>{$$('section').forEach(align);centreCrops()})
document.addEventListener('click',e=>{
  if(e.target.matches('.jump a[href$="-spec"]'))$(e.target.hash).open=true
})
