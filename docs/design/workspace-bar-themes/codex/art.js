// Draw once per palette. The desktop, crops and album covers share the same print.
const paths = {
  moon:'M20.5 14A9 9 0 0 1 10 3.5 9 9 0 1 0 20.5 14Z',
  sun:'M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0',
  Code:'m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16',
  Writing:'m4 16 12-12q1.5-1.5 3 0l1 1q1.5 1.5 0 3L8 20l-5 1Zm10-10 4 4M4 16l4 4',
  Web:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM2 12h20M12 2q-9 10 0 20 9-10 0-20Z',
  Chat:'M4 17a9 8.5 0 1 1 5 3L3 21ZM8 11h.1m3.9 0h.1m3.9 0h.1',
  Music:'M9 17V6l12-3v11M9 17a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0Zm12-3a3.5 3 0 1 1-7 0 3.5 3 0 1 1 7 0Z',
  Ghostty:'M6 3h12q4 0 4 4v10q0 4-4 4H6q-4 0-4-4V7q0-4 4-4Zm1 5 4 4-4 4m6-1h4',
  CPU:'M7 5h10q2 0 2 2v10q0 2-2 2H7q-2 0-2-2V7q0-2 2-2ZM9 9h6v6H9ZM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3M19 9h3m-3 6h3',
  Memory:'M4 6h16q2 0 2 2v9H2V8q0-2 2-2Zm3 4v3m5-3v3m5-3v3M5 17v2m4-2v2m6-2v2m4-2v2',
  Volume:'M3 9h4l6-5v16l-6-5H3ZM16.5 8q3 4 0 8m3-11q5 7 0 14',
  Battery:'M4 5h13q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM22 10v4M12 8l-4 5h5l-4 3',
  Empty:'M4 12h16',
  Clock:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 5v7l-4 3',
  Claude:'M12 2v20M2 12h20M7 3.34l10 17.32M3.34 7l17.32 10M3.34 17 20.66 7M7 20.66 17 3.34',
  star:'M12 1Q13 11 23 12 13 13 12 23 11 13 1 12 11 11 12 1Z',
  wave:'M1 9q3-4 7 0t8 0 7 0M1 15q3-4 7 0t8 0 7 0',
  back:'M6 5v14M19 5 8 12l11 7Z',next:'M18 5v14M5 5l11 7-11 7Z',pause:'M8 5v14M16 5v14',
  close:'M6 6l12 12M6 18 18 6', expand:'M4 10V4h6m4 0h6v6m0 4v6h-6m-4 0H4v-6',
  down:'m6 9 6 6 6-6', branch:'M6 3v12m0 3a3 3 0 1 0 6 0 3 3 0 0 0-6 0Zm3-3q0-6 9-7m3-3a3 3 0 1 0-6 0 3 3 0 1 0 6 0Z'
}
const svg=(body,box='0 0 24 24',cls='icon',aspect='xMidYMid meet')=>`<svg preserveAspectRatio="${aspect}" aria-hidden="true" class="${cls}" viewBox="${box}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`
Object.assign(paths,{'iA Writer':paths.Writing,Safari:paths.Web,Slack:paths.Chat})
const icon=name=>svg(`<path d="${paths[name]}"/>`)
const repeat=(n,fn)=>Array.from({length:n},(_,i)=>fn(i)).join('')
const wallpapers = [
  '121926 657389 c8ced3 111623','100e32 544fb4 75ffe5 100e2b',
  '1c191a 8a7669 fbe3c2 251c19','270f20 b03923 ffa62b 220f19',
  '151e26 537481 d4e9e5 0c1f2a','2c183a bc5980 ffd4be 27162f',
  '181c2a 676486 decfda 1a1927','03213b 007788 79ffd1 051d36',
  '182322 687a6b f5efd8 182422','230e43 8146b6 ffc583 200d41',
  '151821 646675 e4e4ef 151723','071e29 047677 d5fc72 061b21'
]
function print(i,light){
  let seed=(i+1)*3+(light?129:0)
  const random=()=> (seed=seed*16807%2147483647)/2147483647
  const [night,hue,glow,ink]=wallpapers[i].split(' ').map(x=>'#'+x)
  const key='art'+i+(light?'day':'night')
  const grad=(name,colors,x=0,y=1)=>`<linearGradient id="${key+name}" x2="${x}" y2="${y}">${colors.map((c,j)=>`<stop offset="${j/(colors.length-1)}" stop-color="${c}"/>`).join('')}</linearGradient>`
  const paint=name=>'url(#'+key+name+')'
  const origin={2:400,4:920,9:920,11:430}[i],sunX=light?1440-origin:origin
  const sky=light?['#fafafa',i===11?'#e6fdaA':glow,'#fff9ed']:[night,hue,glow]
  let body=grad('sky',sky,0,.75)+grad('ridge',[ink,hue],.22,1.5)+grad('veil',[glow,hue,night],.85,.4)
  body+=`<rect width="1440" height="900" fill="${paint('sky')}"/>`
  if(!light)body+=repeat(150,()=>`<circle cx="${~~(random()*1440)}" cy="${~~(random()*440)}" fill="white" opacity="${random()*.7}" r="${random()*1.7}"/>`)
  const silk=[1,4,6,10].includes(i)
  if(i===11){
    // A stepped waterfront and two elevated lines, laid out on the same map grid.
    body+='<circle cx="'+sunX+'" cy="304" r="144" fill="'+(light?'#fff':glow)+'"/>'
    body+=repeat(3,j=>repeat(42,k=>{
      const x=k*36, h=80+Math.floor(random()*23)*15, y=515+j*126-h
      return `<g transform="translate(${x} ${y})" opacity="${light?.30+.15*j:.42+.29*j}">
      <path fill="${[hue,night,ink][j]}" d="M0 0h38v${h+200}H0Z"/>
      <path fill="${glow}" opacity=".15" d="M0 0h7v${h}H0Z"/>
      ${repeat(8,n=>random()<.48?`<path stroke="${glow}" opacity=".75" stroke-width="3" d="M12 ${n*14+9}h${random()*19}"/>`:'')}</g>`
    }))
    body+=repeat(2,j=>`<g transform="translate(0 ${j*94})"><path d="M-50 470H300Q345 470 385 510L565 690Q605 730 660 730H1020Q1070 730 1110 690L1470 330" fill="none" stroke="${j?'#5ffde8':glow}" stroke-width="9"/>${[[124,470],[475,600],[730,730],[963,730],[1240,560]].map(([x,y])=>`<circle cx="${x}" cy="${y}" r="13" fill="${ink}" stroke="${j?'#5ffde8':glow}" stroke-width="7"/>`).join('')}</g>`)
  }else if(silk){
    body+=repeat(6,j=>{
      const x=280+random()*600, y=120+j*88
      const d=`M-20 ${y} C${x} ${y-420} ${x} ${y+550} 1460 ${y-120}`
      return `<path d="${d} V910H-20Z" opacity="${light?.14:.65}" fill="${paint('veil')}"/>`+
        repeat(14,k=>`<path d="${d}" transform="translate(0 ${k*k*.7})" stroke="${light?hue:glow}" stroke-opacity="${.53/(k+1)}" fill="none"/>`)
    })
  }else{
    body+=`<circle cx="${sunX}" cy="317" r="${i%2?135:87}" fill="${light?'white':glow}"/>`
    if(i===9)body+=repeat(3,k=>`<ellipse cx="${sunX}" cy="317" rx="${290+k*96}" ry="${80+k*46}" transform="rotate(-24 ${sunX} 317)" fill="none" stroke="white" stroke-width="2" opacity=".6"/><circle cx="${sunX+(290+k*96)*.913}" cy="${317-(290+k*96)*.407}" r="${12-k*3}" fill="white"/>`)
    body+=repeat(24,()=>`<ellipse cx="${~~(random()*1440)}" cy="${~~(random()*340+130)}" rx="${~~(random()*220)}" ry="${random()*4}" fill="white" opacity=".13"/>`)
    body+=repeat(5,j=>{
      let y=0
      const line=repeat(361,k=>{
        const x=k*4
        y=.91*y+random()*13-6.5
        const ridge=445+j*77+Math.cos(x/178+i+j*3)*66+Math.sin(x/64+j)*23-Math.abs(x-sunX)*.22
        return x+','+Math.round(ridge+y*(i===7?.18:1))+' '
      })
      return `<polygon points="0,900 ${line}1440,900" fill="${paint('ridge')}" opacity="${(light?.09:.25)+j*(light?.054:.155)}"/>`
    })
    if([0,5,7,9].includes(i)){
      body+=`<rect y="584" width="1440" height="316" fill="${light?'white':glow}" opacity=".34"/>`+
        repeat(410,()=>{const y=random()*316;return `<rect x="${(random()>.28?sunX+(random()-.5)*(100+y):random()*1440)-60}" y="${584+y}" width="${random()*115}" height="${random()*4}" fill="${random()>.45?glow:'#fff'}" opacity="${.7-y/500}"/>`})
    }
    body+=repeat(8,k=>`<path d="M-10-4Q-2-4 0 1Q2-4 11-5Q3-2 0 4Z" fill="${ink}" opacity=".72" transform="translate(${720+k*33} ${264+Math.sin(k)*35-k*12}) scale(${.45+random()})"/>`)
  }
  return `<symbol id="${key}" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice">${body}</symbol>`
}
const art=i=>`<svg class="art" aria-hidden="true"><use class="night" href="#art${i}night"/><use class="day" href="#art${i}day"/></svg>`
document.body.insertAdjacentHTML('afterbegin',`<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>${[2,4,9,11].map(i=>print(i,false)+print(i,true)).join("")}</defs></svg>`)
Object.assign(paths,{
 Codex:'M9 4Q13 0 17 5Q23 6 21 12Q23 18 17 19Q13 24 8 20Q1 20 3 13Q0 7 6 5ZM8 10l4-2 4 2v5l-4 2-4-2ZM8 10V5M12 8l5-3m-1 5 5 3m-5 2v5m-4-3-5 3m1-5-5-3',
 Copilot:'M3 12q-2-9 8-7l1 2 1-2q10-2 8 7v5q-9 8-18 0ZM3 11q9 4 9-4 0 8 9 4M9 15v2m6-2v2',
 Antigravity:'M2 18C9 18 8 4 12 4s3 14 10 14M6 17q6-8 12 0',
 cup:'M3 9h14v5q0 7-7 7t-7-7ZM17 10q8 0 4 5l-4 1M7 6V3m5 3V2',
 mute:'M3 9h4l6-5v16l-6-5H3ZM17 9l6 6m0-6-6 6',
 warn:'M12 2 1 21h22ZM12 9v5m0 3v.3',check:'m4 13 5 5L20 6',prev:'m15 6-6 6 6 6',forward:'m9 6 6 6-6 6',
 off:'M3 3l18 18M4 8v12h6v-6M9 4h11v11M14 4v6h6M14 18v2h2',
 laptop:'M4 17V5h16v12ZM2 20h20',display:'M2 4h20v13H2ZM12 17v3M8 20h8',
 headphones:'M3 15v-3a9 9 0 0 1 18 0v3M3 13h4v7H3ZM17 13h4v7h-4Z',
 speaker:'M5 2h14v20H5ZM12 6v1m4 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
 refresh:'M21 10a9 9 0 1 0-2 8M21 4v6h-6',folder:'M2 5h8l2 3h10v12H2Z',
 ring:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0',square:'M4 4h16v16H4Z',tri:'M12 3 2 20h20Z',
 diamond:'M12 2 2 12l10 10 10-10Z',bars:'M5 7v10m7-14v18m7-14v10',cross:'M12 3v18M3 12h18'
})
