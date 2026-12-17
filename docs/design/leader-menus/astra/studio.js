const $ = (node, selector) => node.querySelector(selector);
const all = (node, selector) => [...node.querySelectorAll(selector)];
const paths = {
  back:'M9 4H22V20H9L2 12Z M12 9L18 15M18 9L12 15',
  app:'M3 5Q3 3 5 3H19Q21 3 21 5V19Q21 21 19 21H5Q3 21 3 19Z M7 7h.2M11 7h.2',
  folder:'M2 6Q2 4 4 4H10L13 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z M3 10H21',
  url:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12H21M12 3Q4 12 12 21Q20 12 12 3',
  cmd:'M4 5L11 12L4 19M13 19H21',
  switch:'M3 8H20L16 4M21 16H4L8 20',
  ok:'M4 12L10 18L20 6', warn:'M12 3L22 20H2ZM12 9V13M12 16V16.2', bad:'M5 5L19 19M19 5L5 19',
  wifi:'M2 8Q12 0 22 8M5 12Q12 6 19 12M8 16Q12 13 16 16M12 20h.1',
  battery:'M2 6H20V18H2ZM23 10V14M5 9V15H14V9Z',
  wave:'M2 12H6L9 4L13 20L16 12H22',
  pen:'M4 20L6 14L17 3L21 7L10 18ZM14 6L18 10'
};
const icon = k => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[k]}"/></svg>`;
const base = [
  ['d','Dev','menu'],['b','Studio','launch'],['a','Notes','app'],['f','Files','folder'],['w','Docs','url'],
  ['t','Build','cmd'],['s','Focus','switch'],['p','Previous','back'],['r','Arrange','rearrange'],['e','Reapply','reapply']
];
const extra = [...'1234567890yuioghjklzxc'].map((key,i)=>[key,
  'Mail Photos Chat Logs Tasks Music Pages Home Drafts Map Tests Site Fonts Inbox Work Calls Notes Maps Clock Clips Sync Data'.split(' ')[i],
  ['app','folder','url','cmd'][i%4]]);
extra.push(['Enter','Review','url'],['PageUp','Up','folder']);
const dev = [['r','Repos','menu'],['t','Tests','cmd'],['b','Studio','launch']];
const repos = [['n','Nimble','folder'],['i','Issues','url'],['Enter','Review','url']];
const profiles = {
  monolith:['Silver on slate','Frosted glass, square keys and a short drop.',172,'translateY(-5px)'],
  ember:['Warm segments','The keys lean with the clock. The letters stay upright.',158,'translateY(4px)'],
  halo:['Edge light','One soft glow around the menu. A brighter pill under your finger.',194,'scale(.97)'],
  capsule:['Crystal wells','The bar’s recessed strip turns into two columns of keys.',212,'scale(.95)'],
  overdrive:['Cut on the slant','A sharp bevel on each key. Press a key to fill it.',120,'translateX(-6px)'],
  orchid:['Paired islands','Two lilac islands settle side by side, with wallpaper between them.',196,'translateY(6px)']
};
const plays = ['Open','Wait','Help','Submenu','Repos','Back','Fire','No key','Failed','Report','Close','Hand-off'];
const outcomes = ['Success','Fast','Cancel','Unplaced','Unavailable','Layout issue','Failure','Switch','Rearrange'];
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const mode = () => motion.value==='Lively' && reduced.matches ? 'Calm' : motion.value;
const rate = () => slow.checked && mode()==='Lively' ? 4 : 1;
const ease = 'cubic-bezier(.22,.76,.18,1)';
const fold = 'cubic-bezier(.4,0,.1,1)';
const spring = 'cubic-bezier(.24,1.16,.4,1)';
const cut = 'cubic-bezier(.2,0,0,1)';
function entry(lab){
  const {id,settings:{Place:place}}=lab;
  const [,,ms,from]=profiles[id];
  const right=place.toLowerCase().includes('right')||place==='Pointer'&&lab.point[0]>.5;
  const move=id==='ember'&&/^(left|right)$/i.test(place)?'translateX(-9px)':from;
  return {ms,from:right?move.replace('translateX(-','translateX('):move,curve:id==='capsule'?spring:id==='overdrive'?cut:ease};
}
function animate(el,frames,ms,delay=0,curve=ease) {
  if(!el || mode()==='Off') return;
  if(mode()==='Calm'){
    const exit = frames.at(-1).opacity===0;
    frames = exit ? [{opacity:1},{opacity:0}] : [{opacity:.45},{opacity:1}];
    ms=90; delay=0;
  }
  return el.animate(frames,{duration:ms*rate(),delay:delay*rate(),easing:curve,fill:'backwards'});
}
function schedule(owner,fn,ms) {
  const id=setTimeout(()=>{owner.timers.delete(id);fn()},ms);
  owner.timers.add(id);
}
function clear(owner) {
  owner.timers.forEach(clearTimeout);
  owner.timers.clear();
}
function select(name,values,current=values[0]) {
  return `<label>${name}<select data-field="${name}">${values.map(v=>`<option ${v===current?'selected':''}>${v}</option>`).join('')}</select></label>`;
}
function buttons(list,attr){
  return list.map(v=>`<button data-${attr}="${v}">${v}</button>`).join('');
}
function slider(name,max,value){
  return `<label class="slider">${name}<output>${value}</output><input type="range" data-field="${name}" max="${max}" value="${value}"></label>`;
}
function bar(tab='',card=''){
  return `<div class="bar" aria-hidden="true">
    <div class="zone"><div class="spaces"><span>1</span><b>2</b><span>3</span><span>4</span></div><strong class="wide">${icon('pen')} Notes</strong></div>
    <div class="camera"></div>
    <div class="zone"><strong class="wide">${icon('wave')}<i>24%</i><em></em></strong><strong>${icon('wifi')}${icon('battery')}<i class="wide">84%</i></strong><strong class="time">10:24</strong></div>
  </div><div class="notch"><span class="catch">${tab}</span></div><div class="landing">${card}</div>`;
}
function desktop(small=false){
  return `<div class="desk ${small?'sample':'live'}" tabindex="0" aria-label="${small?'Bench preview':'Leader preview. Press Space to open.'}">
    <div class="wall"><i></i><i></i><i></i><i></i></div>${bar()}
    ${small?'<div class="idle">Choose a run below</div>':'<div class="anchor"></div><div class="toast" role="status"></div>'}
  </div>`;
}
const labs=[];
for(const [id,theme] of Object.entries(themes)){
  const [title,description] = profiles[id];
  const section=document.createElement('section');
  section.id='astra-'+id;
  section.className=id;
  const n=labs.length+1;
  links.insertAdjacentHTML('beforeend',`<a href="#${section.id}">${theme.name}</a>`);
  themePicker.add(new Option(theme.name,section.id));
  section.innerHTML=`
    <div class="intro"><div><span class="index">0${n}</span><h1>${theme.name}</h1></div><p><b>${title}.</b> ${description}</p></div>
    <div class="work">
      <div class="preview">${desktop()}
        <div class="hint"><button data-play="Open"><kbd>Space</kbd> Leader</button><span><b>D</b> Dev → <b>R</b> Repos</span><span><b>B</b> Studio</span><span><b>Esc</b> Close</span></div>
      </div>
      <div class="controls">
        ${select('Keys',['10','3','34','0'])}${select('Help',['Always','Delayed','Never'])}
        ${select('Appearance',['Dark','Light'])}${select('Palette',Object.keys(theme.palettes))}
        ${select('Place',['Centre','Top left','Top','Top right','Left','Right','Bottom left','Bottom','Bottom right','Pointer'])}
        ${select('Screen',['Pointer','Main'])}
        ${slider('See-through',80,100-parseInt(theme.palettes.Original.dark.panel.match(/(\d+)%/)?.[1]||100))}
        ${slider('Roundness',28,theme.panel.radius)}
        ${select('Keys for',['macOS','Windows/Linux'])}${select('Display',['Notch','No notch'])}
        ${select('Toggle apps',['On','Off'])}<button data-play="Open">↻ Open</button>
      </div>
    </div>
    <div class="strip"><h2>Replay</h2>${buttons(plays,'play')}</div>
    <div class="run"><div><h2>Studio <span>/ Bench run</span></h2><p>Hover or tap the card for steps. Tap again to release it.</p><div class="strip">${buttons(outcomes,'outcome')}</div></div>${desktop(true)}</div>
    <details open><summary>State sheet <span>Tap a study to replay it above</span></summary><div class="sheet"></div></details>
    <details><summary>Specification <span>Material, keys and motion</span></summary><div class="spec"></div></details>`;
  $(document,'main').append(section);
  const live=$(section,'.live'),anchor=$(live,'.anchor');
  const lab={id,theme,section,live,anchor,timers:new Set(),depth:0,last:()=>play(lab,'Open'),point:[.64,.48],apps:new Set()};
  labs.push(lab);
  for(const desk of all(section,'.desk')) initialiseBench(desk,lab);
  const controls=$(section,'.controls');
  controls.oninput=e=>{
    if(e.target.type==='range') e.target.previousElementSibling.value=e.target.value;
    configure(lab,e.target.dataset.field);
  };
  section.onclick=e=>{
    const btn=e.target.closest('button');
    if(!btn)return;
    if(btn.dataset.play) play(lab,btn.dataset.play);
    if(btn.dataset.outcome) runSample(lab,btn.dataset.outcome);
    if(btn.dataset.study) study(lab,btn.dataset.study);
    if(btn.dataset.key) press(lab,btn.dataset.key);
  };
  live.onpointerdown=e=>{
    if(e.target===live || e.target===anchor){
      const r=live.getBoundingClientRect();
      lab.point=[(e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height];
      if(!lab.open || lab.settings.Place==='Pointer')play(lab,'Open');
    }
  };
  new ResizeObserver(()=>position(lab)).observe(live);
}
function configure(lab,changed) {
  const {section,theme,id}=lab;
  const s=lab.settings=Object.fromEntries(all(section,'[data-field]').map(el=>[el.dataset.field,el.value]));
  const scheme=s.Appearance.toLowerCase();
  const palette={...theme.palettes.Original[scheme],...theme.palettes[s.Palette][scheme]};
  section.dataset.scheme=scheme;
  section.classList.toggle('flat',s.Display==='No notch');
  const vars={...palette,accent2:palette.accent2||palette.accent,blur:theme.panel.blur+'px',radius:theme.panel.radius+'px',
    round:s.Roundness+'px',alpha:(100-s['See-through'])/100};
  for(const [key,v] of Object.entries(vars)) section.style.setProperty('--'+key,v);
  for(const desk of all(section,'.desk'))desk.dataset.scheme=scheme;
  lab.live.dataset.screen=s.Screen;
  $(lab.live,'.spaces').innerHTML=s.Screen==='Main'?'<b>1</b><span>2</span><span>3</span><span>4</span>':'<span>1</span><b>2</b><span>3</span><span>4</span>';
  spec(lab,vars);
  sheet(lab);
  if(changed==='Roundness'||changed==='See-through')return;
  if(!changed) show(lab,'rest');
  else {
    play(lab,'Open',false);
  }
}
function itemsFor(count,depth){
  if(depth)return depth===1?dev:repos;
  return base.concat(extra).slice(0,count);
}
function cap(key,pc){
  return ({Enter:pc?'Enter':'↩',PageUp:pc?'PgUp':'⇞',Escape:pc?'Esc':'esc',Backspace:'⌫'})[key]||key.toUpperCase();
}
function keycap(key,pc){
  const symbol=!pc&&(key==='Enter'||key==='PageUp');
  return `<kbd class="${symbol?'symbol-key':cap(key,pc).length>=4?'wide-key':/^\d$/.test(key)?'digit':''}">${cap(key,pc)}</kbd>`;
}
function menu(lab,count,depth=0,state=''){
  const pc=lab.settings['Keys for']!=='macOS';
  const items=itemsFor(count,depth);
  const wait=state==='Wait'&&items.length>0;
  const report=state==='Report';
  const cols=items.length>5?2:1;
  const crumbs=depth?`<div class="path"><div class="crumb">Leader <i>›</i> Dev${depth===2?' <i>›</i> Repos':''}</div><button data-key="Backspace" aria-label="Back">${icon('back')}</button></div>`:'';
  const rim=lab.id==='halo'?'<div class="rim"></div>':'';
  const feedback=state==='No key'?'No key for Q':state==='Failed'?'Files could not open.':'';
  const notice=`<div role="status" class="feedback">${feedback}</div>`;
  if(report)return `<div class="panel notice">${rim}<div class="message"><b>Build failed</b><span>Could not find the project folder.</span><button data-key="Escape">${keycap('Escape',pc)} Close</button></div></div>`;
  if(!items.length)return `<div class="panel notice">${rim}<div class="message">Nothing in this menu yet.</div>${notice}</div>`;
  const rows=Math.ceil(items.length/cols);
  const columns=Array.from({length:cols},(_,column)=>{
    const keys=items.slice(column*rows,(column+1)*rows).map(([key,name,type],row)=>{
      const sub=type==='menu';
      const pressed=state==='Fire'&&key==='a'||state==='Hand-off'&&key==='b';
      return `<button class="tile${pressed?' pressed':''}" data-key="${key}" data-wave="${row}" ${sub?'aria-haspopup="true"':''}>
        ${keycap(key,pc)}<span>${name}</span>${sub?'<i aria-hidden="true">›</i>':''}</button>`;
    });
    return `<div class="column">${keys.join('')}</div>`;
  });
  const prompt=lab.settings.Help==='Never'?'<span class="prompt">Press a key.</span>':'<button class="prompt" data-key="?">Press a key, or <kbd>?</kbd> for options.</button>';
  const wells=rows>8&&['orchid','capsule'].includes(lab.id)?'<div class="wells" aria-hidden="true"><i></i><i></i></div>':'';
  return `<div class="panel ${cols===2?'paired':'single'} ${wait?'waiting':''} ${rows>8?'long':''}">
    ${rim}${wells}${crumbs}<div class="keys" ${wait?'inert':''}>${columns.join('')}</div>${wait?prompt:''}${notice}</div>`;
}
function position(lab){
  const {anchor,live,settings:s}=lab;
  const panel=anchor.firstElementChild;
  if(!panel||!s)return;
  const place=s.Place.toLowerCase(),pointer=place==='pointer';
  const x=place.includes('left')?0:place.includes('right')?1:.5;
  const y=place.includes('top')?0:place.includes('bottom')?1:.5;
  const w=live.clientWidth,h=live.clientHeight;
  const clamp=(n,min,max)=>Math.max(min,Math.min(n,max));
  const originX=pointer?w*lab.point[0]:8+(w-16)*x;
  const originY=pointer?h*lab.point[1]:48+(h-56)*y;
  const px=clamp(originX-panel.offsetWidth*x,8,w-panel.offsetWidth-8);
  const py=clamp(originY-panel.offsetHeight*y,48,h-panel.offsetHeight-8);
  panel.style.left=`${px}px`;
  panel.style.top=`${py}px`;
  panel.style.transformOrigin=pointer?`${w*lab.point[0]-px}px ${h*lab.point[1]-py}px`:`${x*100}% ${y*100}%`;
  panel.classList.toggle('above',py+panel.offsetHeight+42>h);
}
function reveal(lab,panel){
  for(const el of all(panel,'.tile')){
    const side=el.parentElement.previousElementSibling?1:-1;
    const move=lab.id==='orchid'?`translateX(${side*-4}px)`:'translateY(-3px)';
    const hard=lab.id==='overdrive';
    animate(el,[{transform:hard?'translateX(-2px)':move,opacity:hard?1:.68},{transform:'none',opacity:1}],hard?90:132,Math.min(56,el.dataset.wave*10),hard?cut:ease);
  }
}
function show(lab,action='Open',state=''){
  const {anchor,settings:s,id}=lab;
  const old=anchor.firstElementChild;
  const navigating=action==='enter'||action==='back';
  const bounds=el=>({left:`${el.offsetLeft}px`,top:`${el.offsetTop}px`,width:`${el.offsetWidth}px`,height:`${el.offsetHeight}px`});
  const previous=navigating&&old?bounds(old):null;
  lab.open=true;
  lab.report=state==='Report';
  lab.wait=state==='Wait'&&(+s.Keys>0||lab.depth>0);
  anchor.innerHTML=menu(lab,+s.Keys,lab.depth,state);
  position(lab);
  const panel=anchor.firstElementChild;
  if(panel.matches('.long'))trackScroll(panel);
  if(action==='rest')return;
  const {ms,from,curve}=entry(lab);
  if(navigating){
    const dir=action==='enter'?1:-1;
    if(previous&&mode()==='Lively'){
      const next=bounds(panel);
      animate(panel,[{...previous,overflow:'clip'},{...next,overflow:'clip'}],140,0,curve);
    }
    for(const el of all(panel,'.keys,.crumb'))animate(el,[{opacity:.6,transform:`translateX(${dir*12}px)`},{opacity:1,transform:'none'}],166);
  }else{
    if(id!=='overdrive'||mode()==='Calm')animate(panel,[{opacity:.75},{opacity:1}],ms);
    if(mode()==='Lively')animate(panel,[{transform:from},{transform:'none'}],ms,0,curve);
    if(!lab.wait)animate($(panel,'.rim'),[{opacity:0},{opacity:1}],160,40);
    if(!lab.wait&&!lab.report)reveal(lab,panel);
  }
  if(lab.wait&&s.Help!=='Never')schedule(lab,()=>help(lab),2000);
}
function trackScroll(panel){
  const keys=$(panel,'.keys');
  const ratio=8/$(keys,'.column').childElementCount;
  panel.style.setProperty('--thumb',`${320*ratio}px`);
  keys.onscroll=()=>{
    panel.style.setProperty('--scroll',`${keys.scrollTop*ratio}px`);
    keys.classList.toggle('end',keys.scrollTop+keys.clientHeight>=keys.scrollHeight-1);
  };
}
function help(lab,force=false){
  if(!lab.wait||(!force&&lab.settings.Help==='Never'))return;
  clear(lab);lab.wait=false;
  const panel=lab.anchor.firstElementChild;
  panel.classList.remove('waiting');
  $(panel,'.keys').inert=false;
  $(panel,'.prompt').remove();
  $(panel,'.feedback').textContent='';
  animate($(panel,'.rim'),[{opacity:0},{opacity:1}],160,40);
  animate(panel,[{opacity:.45},{opacity:1}],128);
  reveal(lab,panel);
}
function closeMenu(lab,type){
  clear(lab);lab.open=false;
  const panel=lab.anchor.firstElementChild;
  if(!panel)return;
  panel.inert=true;
  const handoff=['launch','switch','back'].includes(type);
  const hard=lab.id==='overdrive';
  const rise=Math.min(40,Math.max(0,panel.offsetTop-30));
  const transform=handoff?`translateY(-${rise}px) scale(.94)`:type?'translateY(-9px) scale(.97)':'scale(.97)';
  const anim=animate(panel,[{opacity:1,transform:'none'},{opacity:0,transform}],hard?80:122,type?58:0,hard?cut:fold);
  if(anim){
    anim.effect.updateTiming({fill:'both'});
    anim.onfinish=()=>panel.remove();
  }else panel.remove();
}
function feedback(lab,text){
  const fb=$(lab.anchor,'.feedback');
  fb.textContent=text;
  animate(fb,[0,-3,2,-1,0].map(x=>({transform:`translateX(${x}px)`})),190);
  schedule(lab,()=>{if(fb.textContent===text)fb.textContent=''},1600);
}
function press(lab,key){
  if(!lab.open)return;
  const panel=lab.anchor.firstElementChild;
  if(key==='Escape'||key==='Backspace'&&(!lab.depth||lab.report)){closeMenu(lab);return}
  if(lab.report)return;
  if(key==='?'){help(lab);return}
  const item=itemsFor(+lab.settings.Keys,lab.depth).find(it=>it[0]===key);
  const btn=all(panel,'.tile').find(el=>el.dataset.key===key);
  if(key==='Backspace'||item?.[2]==='menu'){
    clear(lab);
    if(!lab.depth)lab.savedScroll=$(panel,'.keys').scrollTop;
    lab.depth+=key==='Backspace'?-1:1;
    show(lab,key==='Backspace'?'back':'enter',lab.wait?'Wait':'');
    if(!lab.depth)$(lab.anchor,'.keys').scrollTop=lab.savedScroll||0;
    return;
  }
  if(!item){
    feedback(lab,'No key for '+cap(key,lab.settings['Keys for']!=='macOS'));
    return;
  }
  const [,name,type]=item;
  btn.classList.add('pressed');
  animate($(btn,'kbd'),[{transform:'none'},{transform:'translateY(2px)'}],58);
  animate(btn,[{opacity:1},{opacity:.62},{opacity:1}],104);
  closeMenu(lab,type);
  if(lab.id==='halo'&&mode()==='Lively'){
    btn.classList.add('glowing');
    schedule(lab,()=>btn.classList.remove('glowing'),104*rate());
  }
  if(['launch','switch','rearrange','reapply','back'].includes(type)){
    startRun(lab.live,({switch:'Switch',back:'Switch',rearrange:'Rearrange',reapply:'Rearrange'})[type]||'Success',
      type==='back'?'Writing':type==='switch'?'Focus':'Studio');
  }else if(key==='t'&&!lab.depth){
    schedule(lab,()=>show(lab,'report','Report'),210*rate());
  }else{
    const hide=type==='app'&&lab.settings['Toggle apps']==='On'&&lab.apps.has(name);
    if(type==='app')hide?lab.apps.delete(name):lab.apps.add(name);
    const toast=$(lab.live,'.toast');
    schedule(lab,()=>{
      toast.textContent=hide?`${name} hidden`:type==='cmd'?`${name} started`:`${name} opened`;
      schedule(lab,()=>toast.textContent='',1350);
    },mode()==='Off'?0:mode()==='Calm'?90:180*rate());
  }
}
function play(lab,action,scroll=true){
  const {live,settings:s}=lab;
  clear(lab);resetRun(live);lab.depth=0;lab.savedScroll=0;
  $(live,'.toast').textContent='';
  if(!+s.Keys && !['Open','Close','Report','No key'].includes(action)){
    $(lab.section,'[data-field="Keys"]').value=s.Keys='10';
    sheet(lab);
  }
  lab.last=()=>play(lab,action);
  if(action==='Open'||action==='Wait'||action==='Help'){
    show(lab,'Open',action!=='Open'||s.Help!=='Always'?'Wait':'');
    if(action==='Help')schedule(lab,()=>help(lab,true),420*rate());
  }else if(action==='Report')show(lab,'report','Report');
  else if(action==='Failed'){show(lab,'rest');feedback(lab,'Files could not open.')}
  else{
    lab.depth=action==='Back'?2:action==='Repos'?1:0;
    show(lab,'rest');
    const key=({Submenu:'d',Repos:'r',Back:'Backspace',Fire:'a','No key':'q',Close:'Escape','Hand-off':'b'})[action];
    press(lab,key);
  }
  if(scroll)bringIntoView(live);
}
function bringIntoView(el){
  const r=el.getBoundingClientRect();
  if(r.top<$(document,'nav').offsetHeight||r.bottom>innerHeight)el.scrollIntoView({block:'start'});
}
const steps=[
  ['app','Notes','Opening app…'],['cmd','Build','Running command…'],
  ['url','Docs','Opening URL…'],['folder','Files','Opening folder…'],['switch','Workspace 2','Working…']
];
const issues={
  Failure:['1 problem','Build folder missing.',1],
  Unplaced:['1 window unplaced','Notes could not move.',0],
  Unavailable:['1 unavailable','Files could not open.',3],
  'Layout issue':['Layout incomplete','The second display is offline.',4]
};
const benches={
  Studio:{profileId:'studio',color:2,glyph:'bars'},
  Focus:{profileId:'focus',color:6,glyph:'diamond'},
  Writing:{profileId:'writing',color:1,glyph:'tri'}
};
const glyphs={
  ring:'M15.5 10a5.5 5.5 0 1 1-11 0 5.5 5.5 0 1 1 11 0',
  square:'M5 5h10v10H5z',tri:'M10 4.5l6 10.5H4z',diamond:'M10 3.5l6.5 6.5-6.5 6.5-6.5-6.5z',
  bars:'M5 6.5h10M5 10h10M5 13.5h6',cross:'M10 4v12M4 10h12'
};
function hash(text){
  let n=0;
  for(let i=0;i<text.length;i++)n=(31*n+text.charCodeAt(i))>>>0;
  return n;
}
function plateColour({profileId,color}){
  return color>=1&&color<=6?color:hash(profileId)%6+1;
}
function plateGlyph({profileId,glyph}){
  return glyph??Object.keys(glyphs)[hash(`${profileId}:g`)%6];
}
function plate(name){
  const bench=benches[name]??{profileId:name};
  return `<span class="plate c${plateColour(bench)}" aria-hidden="true"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"><path d="${glyphs[plateGlyph(bench)]}"/></svg></span>`;
}
function benchHeader(name,label,ratio){
  return `<div class="ears"><b>${plate(name)}${name}</b><span>${label}</span><b class="ratio">${ratio}</b></div>`;
}
const openClip='inset(0 0% 0% round 11px 11px 0 0)';
const stepFrom={monolith:'translateY(4px)',ember:'translateX(-7px)',halo:'scale(.95)',capsule:'translateY(-4px)',overdrive:'translateX(-9px)',orchid:'translateY(5px)'};
function initialiseBench(desk,lab){
  const slot=$(desk,'.landing');
  const run=desk.run={desk,slot,lab,timers:new Set()};
  function details(on){
    if(!slot.firstElementChild)return;
    clearTimeout(run.leave);
    const open=on||run.pinned;
    if(slot.classList.contains('expanded')!==open){
      slot.classList.toggle('expanded',open);
      if(open)animate($(slot,'.results'),[{opacity:0,transform:'translateY(-4px)'},{opacity:1,transform:'none'}],145);
    }
    if(!open&&run.expired)run.leave=setTimeout(()=>finish(run),360);
  }
  slot.onpointerenter=e=>{if(e.pointerType==='mouse')details(true)};
  slot.onpointerleave=()=>details(false);
  slot.onfocusin=()=>details(true);
  slot.onfocusout=()=>{run.pinned=false;details(false)};
  slot.onclick=()=>{run.pinned=!run.pinned;details(run.pinned)};
}
function resetRun(desk){
  const run=desk.run;
  clear(run);clearTimeout(run.leave);
  for(const animation of $(desk,'.notch').getAnimations({subtree:true}))animation.cancel();
  run.slot.replaceChildren();
  run.slot.className='landing';
  run.expired=run.pinned=false;
  desk.classList.remove('running','flash','handoff');
}
function finish(run){
  const {slot,desk}=run;
  if(slot.classList.contains('expanded')){run.expired=true;return}
  const card=slot.firstElementChild;
  if(!card)return;
  card.inert=true;
  animate($(card,'.inside'),[{opacity:1},{opacity:0}],110)?.effect.updateTiming({fill:'forwards'});
  const anim=animate(card,[{clipPath:openClip,opacity:1},{clipPath:run.closed,opacity:mode()==='Calm'?0:1}],260,48,fold);
  if(anim){
    anim.effect.updateTiming({fill:'both'});
    anim.onfinish=()=>{if(card.isConnected)resetRun(desk)};
  }else resetRun(desk);
}
function runSample(lab,outcome){
  const desk=$(lab.section,'.sample');
  lab.last=()=>runSample(lab,outcome);
  bringIntoView(desk);
  startRun(desk,outcome);
}
function startRun(desk,outcome,name='Studio'){
  resetRun(desk);
  const run=desk.run,{slot,lab}=run;
  const speed=rate(),issue=issues[outcome],cancel=outcome==='Cancel',restore=outcome==='Rearrange',swap=outcome==='Switch';
  const label=swap?'→ Switch':restore?'Rearrange':'Launch';
  desk.classList.add('running','handoff');
  const notch=$(desk,'.notch');
  const tab=$(notch,'.catch');
  tab.innerHTML=plate(name);
  animate(tab,[{transform:'translateY(-8px)',opacity:0},{transform:'none',opacity:1}],120,48);
  if(outcome==='Fast'){
    schedule(run,()=>{
      desk.classList.remove('handoff');
      desk.classList.add('flash');
      if(!reduced.matches)animate(notch,[{opacity:.35},{opacity:1},{opacity:.7}],240);
      schedule(run,()=>resetRun(desk),560*speed);
    },180*speed);
    return;
  }
  if(mode()==='Lively'){
    const stretch=animate(tab,[{width:'78px'},{width:'146px'}],120,180,fold);
    stretch.effect.updateTiming({fill:'both'});
  }
  const sequence=restore?[['app','Notes'],['app','Editor'],['app','Browser']]:swap?
    [['switch','Workspace 2','Moving windows…'],['app','Notes','Focusing window…']]:steps;
  const total=sequence.length;
  function update(n,phase='active'){
    const done=phase==='done',stopping=phase==='stopping';
    const tone=done?(outcome==='Failure'?'bad':issue||cancel?'warn':'ok'):swap?'switch':'active';
    const [kind,title,sub]=sequence[Math.min(n,total-1)];
    const result=issue||[cancel?'Cancelled':restore?`${name} arranged`:swap?`Switched to ${name}`:`${name} is ready`,
      `${n} of ${total} settled${cancel?'':' · Workspace 2'}`];
    const percent=Math.round(n/total*100);
    const inside=$(slot,'.inside');
    slot.dataset.tone=tone;
    $(inside,'.ratio').textContent=`${n} / ${total}`;
    const row=$(inside,'.step');
    row.innerHTML=`<span class="symbol">${icon(done?tone:kind==='app'&&n===0?'pen':kind)}</span>
      <div><b>${done?result[0]:title}</b><small>${done?result[1]:stopping?'Finishing current step…':restore?'Placing window…':sub}</small></div>
      ${done&&issue?'<span class="detail">Details <i>›</i></span>':done&&cancel?'':`<strong style="--pct:${percent}%">${done?'✓':percent+'%'}</strong>`}`;
    if(n>0||done)animate(row,[{opacity:.4,transform:stepFrom[lab.id]},{opacity:1,transform:'none'}],148);
    const cells=all(inside,'.meter i');
    cells.forEach((el,i)=>{
      if(i<n&&!el.classList.contains('lit')){
        el.classList.add('lit');
        animate(el,[{transform:'scaleX(0)'},{transform:'none'}],165);
      }
    });
    $(inside,'.results').innerHTML=sequence.map(([k,item],i)=>`<div>${icon(k)}${item}<span>${done&&issue&&i===issue[2]?issue[0]:i<n?'Done':done?'Skipped':i===n?stopping?'Finishing':'Working':'Waiting'}</span></div>`).join('');
    if(done){
      const short=mode()!=='Lively'||reduced.matches;
      schedule(run,()=>finish(run),(issue?(short?3200:4200):(short?1000:1550))*speed);
    }
  }
  schedule(run,()=>{
    slot.innerHTML=`<button class="bench" aria-label="${name} step results"><div class="inside">
      ${benchHeader(name,label,'')}
      <div class="progress"><div class="step" role="status"></div><div class="meter">${'<i></i>'.repeat(total)}</div><div class="results"></div></div>
    </div></button>`;
    const card=slot.firstElementChild;
    run.closed='inset(0 calc(50% - 39px) calc(100% - 10px) round 0 0 11px 11px)';
    if(lab.id==='orchid'){
      animate($(card,'.ears'),[{clipPath:'inset(0 calc(50% - 73px) 0 round var(--radius))'},{clipPath:'inset(0 round var(--radius))'}],196,0,fold);
      animate($(card,'.progress'),[{clipPath:'inset(0 8% 100% round var(--radius))'},{clipPath:'inset(0 0% 0% round var(--radius))'}],212,40,fold);
    }else animate(card,[{clipPath:'inset(0 calc(50% - 73px) calc(100% - 30px) round 0 0 11px 11px)'},{clipPath:openClip}],252,0,fold);
    const leave=animate(tab,[{opacity:1},{opacity:0}],100,48);
    if(leave)leave.onfinish=()=>{
      desk.classList.remove('handoff');
      for(const animation of tab.getAnimations())animation.cancel();
    };
    else desk.classList.remove('handoff');
    for(const el of all(card,'.ears>*,.step,.meter'))animate(el,[{opacity:0},{opacity:1}],140,76);
    update(0);
    const tick=490*speed;
    for(let i=1;i<(cancel?2:total);i++)schedule(run,()=>update(i),i*tick);
    if(cancel)schedule(run,()=>update(1,'stopping'),2*tick);
    schedule(run,()=>update(cancel?2:total,'done'),(cancel?3:total)*tick);
  },300*speed);
}
const endpoints={Square:[0,0],Round:[0,28],Clear:[80,0],Soft:[80,28],Warm:[80,6]};
const studies=[
  ['Wait','Delayed help',3],['Repos','Two levels deep',3,2],['Fire','Pressed key',3],
  ['No key','No key for Q',3],['Report','Failed action',3],['Empty','Empty menu',0],
  ['Short','Three keys',3],['Typical','Ten keys',10],['Overflow','34 keys',34],
  ['Dark','Dark',10],['Light','Light',10],['Failed','Inline failure',3],
  ['Mac','macOS',34],['PC','Windows/Linux',34],
  ['Square','Opaque · 0 px',3],['Round','Opaque · 28 px',3],['Clear','80% · 0 px',3],['Soft','80% · 28 px',3],
  ['Hand-off','Launch Studio',3]
];
function handoffStrip(lab){
  const pressed=menu(lab,3,0,'Hand-off');
  const card=`<div class="bench"><div class="inside">${benchHeader('Studio','Launch','0 / 5')}
    <div class="progress"><div class="step"><span class="symbol">${icon('pen')}</span><div><b>Notes</b><small>Opening app…</small></div></div></div>
    </div></div>`;
  return `<div class="frames" inert>${['Pressed','Caught','Opening'].map((name,i)=>`<div class="frame">
    <div class="scene phase${i}">${bar(plate('Studio'),i===2?card:'')}${i===2?'':pressed}</div>
    <small>${name}</small></div>`).join('')}</div>`;
}
function platformStudy(lab,pc){
  return `<div class="panel single">${lab.id==='halo'?'<div class="rim"></div>':''}<div class="keys"><div class="column">${[['Enter','Review'],['PageUp','Up'],['Escape','Close']].map(([key,label])=>
    `<button class="tile">${keycap(key,pc)}<span>${label}</span></button>`).join('')}</div></div></div>`;
}
function sheet(lab){
  const rows=lab.id==='ember'?[...studies.slice(0,-1),['Warm','80% · 6 px',3],studies.at(-1)]:studies;
  $(lab.section,'.sheet').innerHTML=rows.map(([state,title,count,depth])=>{
    const scheme=state==='Dark'||state==='Light'?state.toLowerCase():lab.settings.Appearance.toLowerCase();
    const palette={...lab.theme.palettes.Original[scheme],...lab.theme.palettes[lab.settings.Palette][scheme]};
    const endpoint=endpoints[state];
    if(endpoint){palette.alpha=1-endpoint[0]/100;palette.round=endpoint[1]+'px'}
    const style=Object.entries(palette).map(([k,v])=>`--${k}:${v}`).join(';');
    const platform=state==='PC'||state==='Mac';
    const preview=platform?platformStudy(lab,state==='PC'):state==='Hand-off'?handoffStrip(lab):menu(lab,count,depth,state);
    return `<div class="study ${state.replace(' ','-')} ${endpoint||platform?'compact':''}" data-scheme="${scheme}" style="${style}"><button data-study="${state}">${title} <span>↗</span></button>
      <div class="paper"><div class="wall"><i></i><i></i><i></i><i></i></div>${preview}</div></div>`;
  }).join('');
  for(const panel of all(lab.section,'.paper .panel')){
    if(panel.matches('.long'))trackScroll(panel);
    for(const btn of all(panel,'button'))btn.tabIndex=-1;
    panel.onclick=e=>{
      e.stopPropagation();
      study(lab,$(panel.closest('.study'),'[data-study]').dataset.study);
    };
  }
}
function study(lab,state){
  const count=studies.find(row=>row[0]===state)?.[2]??3;
  function set(name,value){
    const field=$(lab.section,`[data-field="${name}"]`);
    field.value=value;
    if(field.type==='range')field.previousElementSibling.value=value;
  }
  set('Keys',count);
  if(state==='Dark'||state==='Light')set('Appearance',state);
  if(endpoints[state]){set('See-through',endpoints[state][0]);set('Roundness',endpoints[state][1])}
  if(state==='Mac'||state==='PC')set('Keys for',state==='Mac'?'macOS':'Windows/Linux');
  configure(lab,'Keys');
  if(state==='Mac'||state==='PC'){
    const keys=$(lab.anchor,'.keys');
    keys.scrollTop=keys.scrollHeight;
  }
  if(plays.includes(state))play(lab,state);
  else bringIntoView(lab.live);
}
function spec(lab,vars){
  const {ms:duration,from,curve}=entry(lab);
  const hard=lab.id==='overdrive';
  const settings={radius:lab.theme.panel.radius,blur:lab.theme.panel.blur,openMs:duration,from,keyMs:hard?90:132,staggerMs:10,maxDelayMs:56,capTravelPx:2,pressMs:58};
  const rows=[
    ['Leader'],
    ['Open / report','transform',`${from} → none`,duration,0,curve],
    ...(!hard?[['Surface','opacity','.75 → 1',duration]]:[]),
    ...(lab.id==='halo'?[['Rim','opacity','0 → 1',160,40]]:[]),
    ['Keys',hard?'translateX':'transform, opacity',hard?'−2 → 0 px':`${lab.id==='orchid'?'X ±4':'Y −3'} → 0 px, .68 → 1`,settings.keyMs,'min(row × 10, 56)',hard?cut:ease],
    ['Help','opacity','.45 → 1',128,'2,000 or ?'],
    ['Submenu / Back','left, top, width, height','current → new bounds at fixed anchor',140,0,curve],
    ['Path and keys','translateX, opacity','±12 → 0 px, .6 → 1',166],
    ['Miss / failed','translateX','0 → −3 → 2 → −1 → 0 px',190],
    ['Press','translateY','0 → 2 px, lip flattens',58],['Flash','opacity','1 → .62 → 1',104],
    ['Close','transform, opacity','Y 0 → −9 px on fire, scale 1 → .97, 1 → 0',hard?80:122,'58 or 0',hard?cut:fold],
    ['Hand-off'],
    ['Launch / switch','transform, opacity','Rise up to 40 px, scale 1 → .94, 1 → 0',hard?80:122,58,hard?cut:fold],
    ['Catch','translateY, opacity','−8 → 0 px, 0 → 1',120,48],
    ['Seam','width','78 → 146 px',120,180,fold],
    ...(lab.id==='orchid'?[
      ['Header','clip-path','146 px → full, rounded',196,300,fold],
      ['Step island','clip-path','height 0 → full, rounded',212,340,fold]
    ]:[['Unfold','clip-path','146 × 30 px → full',252,300,fold]]),
    ['Tab leaves','opacity','1 → 0',100,348],
    ['Run text','opacity','0 → 1',140,376],
    ['Bench'],
    ['Step','transform, opacity',`${stepFrom[lab.id]} → none, .4 → 1`,148],
    ['Meter cell','scaleX','0 → 1',165],
    ['Details','translateY, opacity','−4 → 0 px, 0 → 1',145],
    ['Fast','opacity','.35 → 1 → .7',240,180],
    ['Fold text','opacity','1 → 0',110],['Fold','clip-path','full → 78 × 10 px',260,48,fold],
    ['Calm / reduced','opacity','entry .45 → 1, exit 1 → 0',90]
  ];
  $(lab.section,'.spec').innerHTML=`<div>
    <h3>Motion · ${lab.theme.name}</h3>
    <table><thead><tr>${['Event','Property','From → to','Duration (ms)','Delay (ms)','Curve'].map(k=>`<th>${k}</th>`).join('')}</tr></thead>
    <tbody>${rows.map(([event,prop,values,time,delay=0,easing=ease])=>prop?`<tr>${[event,prop,values,time,delay,easing].map(v=>`<td>${v}</td>`).join('')}</tr>`:`<tr><th colspan="6">${event}</th></tr>`).join('')}</tbody></table>
    <p>Delays for the catch, seam, unfold, tab and run text start at the keypress. Fold delays start at dwell expiry. Calm replaces each move with a fade. Off is instant. Feedback holds 1,600 ms.</p>
    </div><div>
    <h3>${lab.theme.name} · ${lab.settings.Palette} ${lab.settings.Appearance}</h3>
    <p>Pairs on ${lab.theme.wallpapers[lab.settings.Appearance==='Dark'?0:1]}. One column through five keys, then two balanced columns in reading order. Eight 40 px rows per viewport. Fade the final 28 px until the end.</p>
    <h3>Keycaps</h3>
    <p>${({monolith:'Obsidian face, 13% ink over the panel, 5 px corners.',ember:'Warm segment, segmentHigh in light, 6 px slant.',halo:'Glass pill over fill, gradient only when active.',capsule:'Crystal pill on segmentHigh, line lip.',overdrive:'Cut segmentHigh face, 8 px slant, active wedge.',orchid:'Pastel segmentHigh face, 28% accent lip.'})[lab.id]} A 24 px face over a 2 px lip. Press moves the face down to the base. macOS: 34 px column, ↩ and ⇞ at 500 15 px system-ui. Windows/Linux: ${['overdrive','ember'].includes(lab.id)?54:46} px column, Enter and PgUp at 600 12 px Geist Mono.</p>
    <div class="paper cap-spec" inert>${platformStudy(lab,false)}${platformStudy(lab,true)}</div>
    <pre>.leader-overlay[data-theme="${lab.id}"] {
  --leader-open-ms: ${duration}ms;
  --leader-open-from: ${from};
  --leader-ease: ${curve};
  --leader-tint: rgb(from ${vars.panel} r g b / ${vars.alpha});
  --leader-key: ${vars.accent};
  --leader-radius: ${vars.round};
  --leader-blur: ${vars.blur};
}</pre>
    <pre>const ${lab.id}Leader = ${JSON.stringify(settings,null,2)} as const;</pre>
    <p>Clean / problem dwell 1,550 / 4,200 ms; reduced 1,000 / 3,200. Leave 360 ms after expiry. Fast: 180 ms run, rim 560 ms. Calm (also reduced Lively): 90 ms fades only. Off: instant. 0.25× stretches Lively traces, not the help preference.</p>
    <p>Keep the selected corner, edge midpoint or centre fixed. Inherit radius until explicitly set. Tint alpha = 1 − See-through / 100. At 80%, use text shadow and at least 12.6 px of blur, without a backing layer. Retire Style; no new action kinds.</p></div>
    <div><h3>Resolved tokens</h3>${Object.entries(vars).map(([key,value])=>`<div class="token"><i style="background:${value}"></i>--${key} <code>${value}</code></div>`).join('')}</div>`;
}
function current(){
  const top=$(document,'nav').offsetHeight+70;
  return labs.filter(l=>l.section.getBoundingClientRect().top<=top).at(-1)||labs[0];
}
function highlight(){
  const selected=current();
  themePicker.value=selected.section.id;
  all(links,'a').forEach((a,i)=>{
    if(labs[i]===selected&&!a.hasAttribute('aria-current')){
      a.setAttribute('aria-current','true');
      links.scrollLeft=a.offsetLeft-links.offsetLeft-12;
    }else if(labs[i]!==selected)a.removeAttribute('aria-current');
  });
}
for(const lab of labs){
  configure(lab);
  lab.live.onpointermove=e=>{
    if(!lab.open){
      const rect=lab.live.getBoundingClientRect();
      lab.point=[(e.clientX-rect.left)/rect.width,(e.clientY-rect.top)/rect.height];
    }
  };
}
window.addEventListener('scroll',highlight,{passive:true});
themePicker.onchange=()=>document.getElementById(themePicker.value).scrollIntoView();
highlight();
replay.onclick=()=>current().last();
function transport(){
  document.getAnimations().forEach(a=>a.finish());
  slow.disabled=mode()!=='Lively';
  motion.options[0].textContent=reduced.matches?'Lively → Calm':'Lively';
}
motion.options[0].value='Lively';
motion.onchange=transport;
reduced.onchange=transport;
transport();
window.onkeydown=e=>{
  if(e.altKey||e.metaKey||e.ctrlKey||e.repeat)return;
  if(e.target.matches('select,input')&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Enter',' '].includes(e.key))return;
  if(e.target.matches('button,summary,a')&&e.key==='Enter')return;
  if(e.key.length!==1&&!['Backspace','Escape','Enter','PageUp'].includes(e.key))return;
  const lab=current();
  if(e.key===' '){e.preventDefault();play(lab,'Open');return}
  if(!lab.open)return;
  e.preventDefault();
  if(!lab.report){
    const key=e.key,depth=lab.depth;
    lab.last=()=>{
      clear(lab);resetRun(lab.live);
      lab.depth=depth;
      show(lab,'rest',key==='?'?'Wait':'');
      press(lab,key);
      bringIntoView(lab.live);
    };
  }
  press(lab,e.key);
};
