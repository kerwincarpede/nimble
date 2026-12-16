const page = document.body.dataset.page;
const dark = document.documentElement.dataset.mode === 'dark';
const themes = ['Monolith', 'Ember', 'Halo'];
const pages = {
  capsule: ['Capsule sheet', 'Every state on all four edges'],
  panel: ['Repositories', 'Compare the three themes'],
  states: ['Panel states', 'Set up, reconnect and recover'],
  configure: ['Configure', 'Add, reorder and remove repositories']
};
const url = (id, night = dark) => id + (night ? '.dark' : '') + '.html';
const icon = (name, size = 16) =>
  `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 16 16" fill="currentColor">${icons[name]}</svg>`;
const gh = icon('mark-github', 19);
const nimble = `<svg aria-hidden="true" width="23" height="23" viewBox="0 0 120 120" fill="currentColor">
  <rect x="14" y="16" width="42" height="88" rx="11"/>
  <rect opacity=".34" x="64" y="64" width="42" height="40" rx="11"/>
  <rect fill="var(--blue)" x="64" y="16" width="42" height="40" rx="11" transform="translate(6 -7) rotate(-13 85 36)"/>
</svg>`;
function header() {
  return `<header>
    <a class="brand" href="${url('index')}">${nimble} ${page === 'index' ? 'Nimble' : 'GitHub widget'}</a>
    ${page === 'index' ? '<span class="context">Workspace bar</span>' :
      `<nav>${Object.entries(pages).map(([id,[name]]) =>
        `<a href="${url(id)}" ${id === page ? 'aria-current="page"' : ''}>${name}</a>`).join('')}</nav>`}
    <a class="mode" href="${url(page,!dark)}">${icon(dark?'sun':'moon')} ${dark?'Light':'Dark'}</a>
  </header>`;
}
function picker(id, choices, active) {
  return `<div class="picker" role="group" aria-label="${id}">${choices.map(choice =>
    `<button data-select="${id}" aria-pressed="${choice === active}">${choice}</button>`).join('')}</div>`;
}
const repositories = [
  {name:'kerwincarpede/nimble', pushed:'12 min', branch:'main', history:'pppfppppff', prs:6, drafts:1,
   reviews:[[418,'p'],[416,'r']], yours:[[411,'f']], issues:24, assigned:3},
  {name:'northwind/relay', pushed:'2 h', branch:'main', history:'pppppppppp', prs:3, drafts:1,
   reviews:[], yours:[[86,'p']], issues:8, assigned:1},
  {name:'northwind/atlas', pushed:'16 d', branch:'trunk', history:'ppfppppppp', prs:0, drafts:0,
   reviews:[], yours:[], issues:327, assigned:0}
];
const statuses = {
  p:['Passed','check-circle-fill'], f:['Failed','x-circle-fill'],
  r:['Running','clock'], u:['No checks','dash']
};
function status(key) {
  return `<span class="signal ${key}" role="img" aria-label="${statuses[key][0]}">${icon(statuses[key][1],14)}</span>`;
}
const scenarios = {
  clear: ['Passing', '', 'All builds passed.'],
  review: ['Review requested', '3', 'All builds passed.'],
  running: ['Building', '1', 'Building'],
  broken: ['Broken build', '3', 'Broken for 2 h'],
  failed: ['Broken, no requests', '', 'Broken for 2 h'],
  empty: ['No repositories', '', 'Add a repository to see its builds, pull requests and issues.', 'plus'],
  missing: ['GitHub CLI missing', '', 'Install GitHub CLI, then run gh auth login.', 'terminal'],
  signed: ['Signed out', '', 'Run gh auth login to sign in to GitHub.', 'terminal'],
  limited: ['Rate limit', '3', 'GitHub paused checks. Trying again in 12 min.', 'clock'],
  stale: ['Out of date', '3', 'Couldn’t reach GitHub.', 'clock'],
  lost: ['Repository unavailable', '3', 'Can’t open northwind/atlas.', 'alert']
};
function capsule(id) {
  const [label,count,,badge] = scenarios[id];
  const tone = ['broken','failed','limited','stale','lost'].includes(id) ? 'f' : id === 'running' ? 'r' : '';
  return `<button data-scenario="${id}" class="cap git" aria-label="GitHub · ${label}${count ? ' · Needs you '+count : ''}">
    <span class="symbol ${tone}">${gh}${badge ? `<i>${icon(badge,11)}</i>` : ''}</span>${count}
  </button>`;
}
function bar(id,edge='top') {
  const side = ['left','right'].includes(edge);
  return `<div class="bar ${side?'side':''}">
    <span class="cap slots"><b>1</b>2<span>3</span></span>${capsule(id)}
    <span class="cap audio">${icon('unmute',18)}</span>
    <span class="cap time">${side ? '10<br>24':'10:24'}</span>
  </div>`;
}
function summary(id) {
  const [,count,hint] = scenarios[id];
  const rows = !['empty','missing','signed'].includes(id);
  const last = ['limited','stale'].includes(id);
  const health = ['clear','review'].includes(id) ? 'p' : id === 'running' ? 'r' : 'f';
  return `<div class="panel summary" role="tooltip">
    <strong>GitHub <span>${count ? (last?'Last count':'Needs you')+' · '+count : rows?'Nothing needs you':''}</span></strong>
    ${rows ? repositories.map(({name},i)=>{
      const inaccessible = i === 2 && id === 'lost';
      const detail = inaccessible ? 'Unavailable' : i ? 'Passed' :
        (health === 'p' ? 'Passed' : health==='f'?'Broken for 2 h':hint) + (count ? (id === 'running'?' · 1 review':id === 'review'?' · 3 reviews':' · 2 reviews · 1 failing PR'):'');
      return `<div>${inaccessible?icon('alert',14):status(i?'p':health)}<b>${name}</b><span>${detail}</span></div>`;
    }).join(''):''}
    ${!rows || last ? `<p>${hint}${last?' Showing saved results.':''}</p>` : ''}
  </div>`;
}

function link(path, content, cls='', label='') {
  return `<a target="_blank" rel="noopener noreferrer" href="https://github.com/${path}" class="${cls}"
    ${label ? `aria-label="${label}" title="${label}"`:''}>${content}</a>`;
}
function card(repo) {
  const {name,pushed,branch,history,prs,drafts,reviews,yours,issues,assigned} = repo;
  const [owner,slug] = name.split('/');
  const head = history.at(-1);
  const list = (type, filter='') => name+'/'+type+'?q=is%3Aopen+'+(type === 'pulls'?'is%3Apr':'is%3Aissue')+filter;
  const strip = [...history].map((key,i)=>{
    const rev = branch + (i===9 ? '' : '~'+(9-i));
    return link(name+'/commit/'+rev, `<i></i>`, key, `${rev} · ${statuses[key][0]}`);
  }).join('');
  function group(title, items, filter) {
    if (!items.length) return '';
    return `<div class="group">
      ${link(list('pulls',filter), title+' <b>'+items.length+'</b>')}
      ${items.map(([number,key]) => link(name+'/pull/'+number,
        status(key)+' #'+number, 'ticket', `#${number} · ${statuses[key][0]}`)).join('')}
    </div>`;
  }
  return `<article>
    ${link(name, `${icon('repo')}<span>${owner} / <b>${slug}</b></span><small>Pushed ${pushed} ago</small>`,'repo')}
    <div class="build">
      ${link(name+'/commits/'+branch, icon('git-branch',13)+branch,'branch')}
      <div class="history">${strip}</div>
      ${link(name+'/actions',status(head)+(head==='f'?'Broken for 2 h':statuses[head][0]),'result '+head)}
    </div>
    ${head === 'f'?link(name+'/actions/workflows/main.yml', 'Main build '+icon('arrow-up-right',13),'workflow f'):''}
    <div class="stats">
      ${link(list('pulls'),icon('git-pull-request',15)+'Pull requests <b>'+prs+'</b>')}
      ${link(list('issues'),icon('issue-opened',15)+'Issues <b>'+issues+'</b>')}
      ${link(list('pulls','+draft%3Atrue'),'Drafts <b>'+drafts+'</b>')}
      ${link(list('issues','+assignee%3A%40me'),'Assigned to you <b>'+assigned+'</b>')}
    </div>
    ${group('Review requested',reviews,'+review-requested%3A%40me')}
    ${group('Yours',yours,'+author%3A%40me')}
  </article>`;
}
const install = `<a href="https://cli.github.com/" target="_blank" rel="noopener noreferrer" class="btn">Get GitHub CLI ${icon('link-external',13)}</a>`;
function panel(id='broken') {
  const [,,hint] = scenarios[id];
  const cards = repositories.slice(0,id==='lost'?2:3);
  if(page==='panel' && build!=='Broken') {
    cards[0] = {...cards[0],history:'pppfppppf'+(build==='Building'?'r':'p')};
  }
  const waiting = id === 'limited';
  const age = waiting ? 23 : id==='stale'?38:3;
  const count = cards.reduce((sum, r) =>
    sum + r.reviews.length + r.yours.filter(([,state]) => state === 'f').length, 0);
  const first = ['empty','signed','missing'].includes(id);
  const configure = `<a class="btn" href="${url('configure')}">${icon('gear',14)} Configure…</a>`;
  const refresh = `<button class="btn refresh" ${waiting?'disabled':''}>${icon('sync',14)} Refresh</button>`;
  const problem = `<article class="problem">
    <strong>${icon('alert')} northwind/atlas</strong>
    <p>We couldn’t find this repository. It may be private or you may have lost access.</p>
    ${configure}
  </article>`;
  const setup = `<div class="setup">
    ${icon(id==='empty'?'repo':'terminal',28)}
    <strong>${id==='empty'?'No repositories yet':id==='missing'?'Install GitHub CLI':'Sign in to GitHub'}</strong>
    <p>${hint.replace('gh auth login','<code>gh auth login</code>')}</p>
    ${id==='empty'?configure:id==='missing'?install:''}
  </div>`;
  return `<div class="panel">
    <div class="heading"><div><h2>GitHub${first || !count ? '' :
      `<span class="count">${waiting || id==='stale'?'Last count':'Needs you'} · ${count}</span>`}</h2>
      ${first?'':`<small aria-live="polite">Checked ${age} min ago</small>`}</div>
      ${id==='empty'?'':refresh}
    </div>
    ${first?setup:`${waiting || id==='stale' ? `<div class="notice">${icon('clock')} ${hint} Showing saved results.</div>`:''}
      ${id==='lost'?problem:''}${cards.map(card).join('')}`}
  </div>`;
}

const params = new URLSearchParams(location.search);
let theme = themes.find(t=>t===params.get('Theme')) || 'Monolith';
const builds = ['Broken','Building','Passed'];
let build = builds.find(b=>b===params.get('Build')) || 'Broken';
const edges = ['Top','Bottom','Left','Right'];
let edge = edges.find(e=>e===params.get('Edge')) || 'Top';
function hub() {
  return `<main class="hub">
    <section class="intro">
      <div class="kicker">Design study &nbsp; / &nbsp; GPT-6.3 Astra</div>
      <h1>GitHub widget</h1>
      <p>Check your builds at a glance. The number counts pull requests waiting for your review and your own with failing checks.</p>
      <div class="contents">${Object.entries(pages).map(([id,[title,caption]],i)=>
        `<a href="${url(id)}"><em>0${i+1}</em><div><strong>${title}</strong><span>${caption}</span></div>${icon('arrow-right',18)}</a>`).join('')}</div>
      <p class="fine">Sample data · Links open GitHub in your browser.</p>
    </section>
    <section class="preview">
      <div class="wall demo" data-theme>${bar('broken')}${panel()}${summary('broken')}</div>
      ${picker('Theme',themes,theme)}
    </section>
  </main>`;
}
function example(title, content, skin='') {
  return `<section><h3>${title}</h3><div class="wall ${skin}" ${skin?'':'data-theme'}>${content}</div></section>`;
}
function gallery() {
  if (page==='panel') return themes.map(t=>example(t,panel(),t.toLowerCase())).join('');
  const ids = Object.keys(scenarios);
  if (page==='states') return ids.slice(5).map(id=>example(scenarios[id][0],panel(id))).join('');
  return ids.map(id=>example(scenarios[id][0],bar(id,edge.toLowerCase())+summary(id))).join('');
}
function sheet() {
  const text = {
    panel:'Read the last ten commits from left to right. Select a commit, a pull request or a total to open it on GitHub.',
    capsule:'The mark turns red for a broken build and amber while a build runs. Each example shows the summary you get on hover or focus.',
    states:'A clock marks saved results. If a repository disappears, the others keep updating.',
    configure:'In Workspace bar, choose Arrange… beside Widgets. Show GitHub, then choose Configure….'
  };
  return `<main><div class="lead"><div><h1>${pages[page][0]}</h1><p>${text[page]}</p></div>
    <div class="controls">${['capsule','states'].includes(page)?picker('Theme',themes,theme):''}
    ${page==='panel'?picker('Build',builds,build):''}
    ${page==='capsule'?picker('Edge',edges,edge):''}</div></div>
    ${page==='configure'?settings():`<div class="gallery">${gallery()}</div>`}
  </main>`;
}

let names = repositories.map(r=>r.name);
let removed;
const errors = {
  format:['nimble','Use a name like northwind/lens or a link to a repository on github.com.'],
  absent:['northwind/archiv','We couldn’t find this repository. Check the spelling and your access.'],
  private:['northwind/private','You don’t have access to this repository. Ask its owner for access.'],
  duplicate:['','You’ve already added this repository.']
};
function settings() {
  return `<div class="settings">
    <section class="wall"><div class="window">
      <h2>${gh} GitHub</h2>
      <p class="account">${icon('check-circle-fill')} Using the GitHub CLI sign-in for @kerwincarpede</p>
      <div class="interval"><label for="minutes"><b>Check every</b><span>Only while a bar shows GitHub.</span></label>
      <select id="minutes">${[1,2,5,10,15,30].map(n=>`<option ${n===5?'selected':''}>${n} minute${n===1?'':'s'}</option>`).join('')}</select></div>
      <h3>Repositories</h3>
      <div id="list"></div>
      <div class="actions"><button class="btn" id="add">${icon('plus',14)} Add repository</button></div>
      <div id="feedback" role="status"></div>
    </div></section>
    <aside>
      <h3>Try an example</h3><p>Use the sample list or open a dialog below. Changes last until you reload this page.</p>
      ${Object.entries({valid:'Pasted URL',format:'Bad format',absent:'Repository not found',private:'No access',remove:'Remove and undo'}).map(([id,title])=>
        `<button data-example="${id}">${title} ${icon('chevron-right',14)}</button>`).join('')}
      <h3>GitHub CLI missing</h3>
      <div class="window"><p>Install GitHub CLI, then run <code>gh auth login</code> in a terminal. Nimble doesn’t save your token.</p>${install}</div>
    </aside>
    <dialog aria-labelledby="title"><form><h2 id="title">Add repository</h2>
      <label for="repo">Repository</label><input id="repo" autocomplete="off" placeholder="owner/name" aria-describedby="error help">
      <p id="help">Enter owner/name or paste a github.com URL. Nimble checks the repository once when you add it.</p>
      <p id="error" role="alert"></p>
      <div class="actions"><button class="btn" type="button" id="cancel">Cancel</button><button class="btn primary">Add repository</button></div>
    </form></dialog>
  </div>`;
}
const $ = selector => document.querySelector(selector);
function wireSettings() {
  const dialog = $('dialog');
  const input = $('#repo');
  function render() {
    $('#list').innerHTML = names.map((name,i)=>
      `<div class="item">${icon('repo')}<span>${name}</span>
        <button data-move="-1" aria-label="Move ${name} up" ${i?'':'disabled'}>${icon('arrow-up',14)}</button>
        <button data-move="1" aria-label="Move ${name} down" ${i===names.length-1?'disabled':''}>${icon('arrow-down',14)}</button>
        <button data-remove aria-label="Remove ${name}">Remove</button></div>`).join('') || '<p>No repositories yet</p>';
    $('#feedback').innerHTML = removed ? `<span>Removed ${removed.name}.</span><button>Undo</button>` : '';
  }
  function remove(index) {
    removed = {index,name:names.splice(index,1)[0]};
    render();
    $('#feedback button').focus();
  }
  $('#feedback').onclick = event => {
    if(!event.target.closest('button')) return;
    const {index,name} = removed;
    names.splice(index,0,name);
    removed = null;
    render();
    $('#list').children[index].querySelector('[data-remove]').focus();
  };
  $('#list').onclick = event => {
    const button = event.target.closest('button');
    if (!button) return;
    const index = [...$('#list').children].indexOf(button.parentElement);
    if(button.hasAttribute('data-remove')) return remove(index);
    const to = index + Number(button.dataset.move);
    names.splice(to,0,names.splice(index,1)[0]);
    render();
    $('#list').children[to].querySelector('button:enabled').focus();
  };
  function error(key) {
    $('#help').hidden = !!key;
    $('#error').textContent = errors[key]?.[1] || '';
    input.setAttribute('aria-invalid',String(!!key));
  }
  function open(key) {
    input.value = key==='valid'?'https://github.com/northwind/lens/pull/52':errors[key]?.[0] || '';
    error(key);
    dialog.showModal();
    input.focus();
  }
  $('#add').onclick = ()=>open();
  $('#cancel').onclick = ()=>dialog.close();
  input.oninput = ()=>error();
  $('form').onsubmit = event => {
    event.preventDefault();
    let name = input.value.trim();
    if (/^(https?:\/\/)?(www\.)?github\.com\//i.test(name)) {
      const path = new URL(/^https?:/i.test(name)?name:'https://'+name).pathname;
      name = path.split('/').slice(1,3).join('/').replace(/\.git$/i,'');
    }
    if(!/^[\w-]+\/[\w.-]+$/.test(name)) return error('format');
    if(names.some(n=>n.toLowerCase()===name.toLowerCase())) return error('duplicate');
    for (const key of ['absent','private']) if(name===errors[key][0]) return error(key);
    removed = null;
    names.push(name);
    render();
    dialog.close();
  };
  $('aside').onclick = event => {
    const key = event.target.closest('button')?.dataset.example;
    if(key==='remove'){
      if(!names.length) names = repositories.map(r=>r.name);
      remove(names.length-1);
    } else if(key) open(key);
  };
  render();
}

function apply() {
  document.querySelectorAll('[data-theme]').forEach(el=>{
    el.classList.remove(...themes.map(t=>t.toLowerCase()));
    el.classList.add(theme.toLowerCase());
  });
  document.body.dataset.edge = edge;
  $('.mode').href = url(page,!dark)+(params.size?'?'+params:'');
}
document.body.innerHTML = header()+(page==='index'?hub():sheet());
apply();
if(page==='configure') wireSettings();
if(page==='index') {
  const button = $('.demo .git');
  button.setAttribute('aria-describedby','hover');
  $('.summary').id = 'hover';
  button.onpointerenter = () => $('.demo').classList.add('peek');
  button.onfocus = () => $('.demo').classList.add('peek');
  button.onpointerleave = button.onblur = () => $('.demo').classList.remove('peek');
  button.onkeydown = event => {
    if(event.key==='Escape') $('.demo').classList.remove('peek');
  };
}
document.addEventListener('click',event=>{
  const btn = event.target.closest('button');
  if (!btn) return;
  if (btn.dataset.select) {
    btn.parentElement.querySelectorAll('button').forEach(b=>b.setAttribute('aria-pressed',String(b===btn)));
    params.set(btn.dataset.select,btn.textContent);
    if(btn.dataset.select==='Theme') theme = btn.textContent;
    else {
      if(btn.dataset.select==='Build') build = btn.textContent;
      else edge = btn.textContent;
      $('.gallery').innerHTML = gallery();
    }
    apply();
  }
  if (btn.matches('.demo .git')) {
    $('.demo').classList.remove('peek');
    $('.demo').classList.toggle('compact');
  }
  if (btn.matches('.gallery .git')) {
    const tip = btn.closest('.wall').querySelector('.summary');
    tip.hidden = !tip.hidden;
  }
  if (btn.matches('.refresh')) {
    const box = btn.closest('.panel');
    if (box.querySelector('.notice')) box.outerHTML = panel().replace('Checked 3 min ago','Checked just now');
    else if (box.querySelector('small')) box.querySelector('small').textContent = 'Checked just now';
    else btn.textContent = 'Still unavailable';
  }
});
