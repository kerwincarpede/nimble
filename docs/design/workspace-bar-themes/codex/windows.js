const spaces=['Code','Writing','Web','Chat','Music']
const apps=[
  ['Ghostty','nimble — zsh'], ['iA Writer','Field notes'], ['Safari','Type specimen'], ['Slack','Design studio'], [null,'No windows']
]
const rays=svg(repeat(8,n=>`<path transform="rotate(${n*45} 13 13)" stroke-width="1.5" d="M13 1v1.5"/>`),'0 0 26 26','rays')
function gauge(v,ticks=false,stale=false){
  if(ticks)return svg(repeat(20,n=>`<path opacity="${n<Math.round(v/5)?1:.25}" transform="rotate(${n*18} 12 12)" stroke-width="1.5" d="M12 1.5v3"/>`),'0 0 24 24','dial')
  return svg(`<g transform="rotate(-90 12 12)" stroke-width="2.5"><circle cx="12" cy="12" r="9" pathLength="100" opacity=".22"/><circle cx="12" cy="12" r="9" pathLength="100" stroke-dasharray="${stale?"3 3 ".repeat(Math.floor(v/6))+"0":v} 100"/></g>`,'0 0 24 24','dial')
}
function windows(i,k,crop=false){
  if(k===4)return ''
  const win=(title,body,cls)=>`<div class="window ${cls}"><div class="title"><i></i>${title}</div>${body}</div>`
  const cmd='<b>~/dev/nimble</b> &nbsp;'+icon('branch')+' main <strong>&gt;</strong> '
  const fetch=`<div class="fetch"><div class="print">${art(i)}</div><div><b>kai</b>@studio<br><em>─────────────────────</em><br><b>OS</b> &nbsp; &nbsp; ${'macOS'}<br><b>WM</b> &nbsp; &nbsp; Nimble<br><b>Shell</b> &nbsp;zsh 5.9<br><b>Term</b> &nbsp; Ghostty<br><b>Memory</b> 9.8 / 16 GiB<div class="chips">${['#525261','#ed938a','#a5dba9','#f8cd89','#83bffa','#c8a8ec','#92dada','#faf5ee'].map(c=>`<i style="background:${c}"></i>`).join('')}</div></div></div>`
  const term=win('Ghostty &nbsp; / &nbsp; nimble — zsh',`<div class="term">${cmd}fastfetch${fetch}${cmd}git status<br>On branch main<br><em>Your branch is up to date with 'origin/main'.</em><br><br>nothing to commit, working tree clean<br><br>${cmd}<u></u></div>`,'terminal')
  const code=[
    '<em>// Position the Workspace bar</em>',
    '<strong>import</strong> { screen } <strong>from</strong> <b>"./display"</b>','','<strong>export function</strong> <b>bounds</b>(bar: Bar) {',
    '  <strong>const</strong> { width, height } = screen()','  <strong>const</strong> gap = bar.margin','',
    '  <strong>return</strong> {','    x: gap,','    y: height - bar.size - gap,','    width: width - gap * 2,','    height: bar.size,','  }','}'
  ]
  const editor=win('bar.ts &nbsp; — &nbsp; Zed','<div class="editor">'+code.map((l,n)=>`<div><em>${n+1}</em>${l}</div>`).join('')+'</div>','code')
  const music=win('Now playing',`<div class="player"><div class="cover">${art(i)}</div><div><b>Low Tide</b><br>Marine Layer<div class="waveform">${repeat(56,n=>`<i style="height:${5+~~(24*Math.abs(Math.sin(n*.36)*Math.cos(n*2)))}px"></i>`)}</div><div class="transport">1:48 ${icon('back')+icon('pause')+icon('next')} 4:12</div></div></div>`,'music')
  const notes=win('Field notes &nbsp; / &nbsp; iA Writer',`<article><b>14 DECEMBER &nbsp; / &nbsp; CAPE TOWN</b><h3>Along the coast</h3><div class="land">${art(i)}</div>The first light reached the harbour just after six. Across the bay, the mountains were still a single fold of blue.<br><br>We followed the shoreline north, keeping the wind at our backs.</article>`,'notes')
  const web=win('Type specimen &nbsp; / &nbsp; Safari','<article><b>01 &nbsp; / &nbsp; TYPE SPECIMEN</b><h3>Geist</h3><div class="sample">Aa</div>ABCDEFGHIJKLMNOPQRSTUVWXYZ<br>abcdefghijklmnopqrstuvwxyz<br>0123456789</article>','web')
  const chat=win('Design studio &nbsp; / &nbsp; Slack','<article><b>STUDIO &nbsp; / &nbsp; MONDAY</b><h3>Design studio</h3>'+['Morning! I’ve uploaded the new prints.','The second one is my favourite.','Can we try it with the smaller type?','Yes, I’ll bring a sample after lunch.'].map((msg,n)=>`<p><b>${['June','Kai','Iris','June'][n]} &nbsp; 09:${22+n*6}</b><br>${msg}</p>`).join('')+'</article>','chat')
  if(crop)return [term,notes,web,chat][k]
  return [term+editor+music,notes+web,web+chat,chat+notes][k]
}
