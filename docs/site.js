const $ = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
function select(group, index) {
  all(group+' button').forEach((b,i)=>b.setAttribute('aria-pressed',String(i===index)));
}
function choices(group, fn) {
  all(group+' button').forEach((button,i)=>button.onclick=()=>{
    select(group,i);
    fn(i);
  });
}

// This demonstration only changes the page. No microphone or desktop APIs.
const grid = $('#grid');
const numbers = 'one two three four five six seven eight nine'.split(' ');
let mode=0, depth=0, box=[0,0,100,100];
function message(speech, action, hint) {
  $('#spoken').textContent='“'+speech+'”';
  $('#next').textContent=action+' →';
  $('#hint').textContent=hint;
}
function restart() {
  depth=0;
  box=[0,0,100,100];
  grid.style.inset='0';
  grid.hidden=Boolean(mode);
  $('#note').hidden=!mode;
  $('#pin').hidden=true;
  $('#writing').textContent='';
  if(mode) message('Ready to type','Try dictation','Simulate a spoken phrase in the note. No mic needed.');
  else message('Show grid','Try “zoom five”','Choose a square to zoom, then another to click. No mic needed.');
}
function point(i) {
  const [x,y,w,h]=box;
  const left=x+(i%3)*w/3, top=y+Math.floor(i/3)*h/3;
  if(depth===0){
    box=[left,top,w/3,h/3];
    grid.style.inset=[top,100-left-w/3,100-top-h/3,left].map(n=>n+'%').join(' ');
    message('Zoom '+numbers[i],'Try “click two”','Choose a smaller square to place the pointer.');
  } else {
    grid.hidden=true;
    $('#pin').hidden=false;
    $('#pin').style.left=left+w/6+'%';
    $('#pin').style.top=top+h/6+'%';
    message('Click '+numbers[i],'Play again','Target reached. In the app, say “move” with a number to point without clicking.');
  }
  depth++;
}
all('#grid button').forEach((button,i)=>{
  button.disabled=false;
  button.onclick=()=>point(i);
});
$('#reset').hidden=false;
$('.demo-controls').hidden=false;
restart();
choices('#modes',i=>{mode=i;restart()});
$('#reset').onclick=restart;
$('#next').onclick=()=>{
  if(depth===2) return restart();
  if(!mode) return point(depth?1:4);
  const writing=$('#writing');
  if(depth===0){
    writing.textContent='meet me by the lake';
    message('Type meet me by the lake','Try “select all”','The word “type” tells Canopy to enter the words that follow.');
  } else {
    const mark=document.createElement('mark');
    mark.textContent=writing.textContent;
    writing.replaceChildren(mark);
    message('Select all','Play again','The app sends the select-all shortcut to the focused document.');
  }
  depth++;
};

// Use the HTML reference as the single source for the interactive filters.
const groups = new Map();
for (const section of all('#reference section')) {
  const commands = [...section.querySelectorAll('dt')].map(term => {
    const description = term.nextElementSibling;
    return {
      name: term.textContent,
      tip: description.firstChild.textContent.trim(),
      win: Boolean(description.querySelector('small'))
    };
  });
  groups.set(section.querySelector('h3').textContent, commands);
}
let category='All';
function render(){
  const aside=document.querySelector("aside");
  document.querySelector(".library").append(aside);
  const term=$('#search').value.trim().toLowerCase();
  $('#results').replaceChildren();
  let total=0;
  for(const [group,items] of groups){
    if(category!=='All' && group!==category) continue;
    for(const {name,tip,win} of items){
      if(win && $('#platform').selectedIndex>1) continue;
      if(!(name+' '+tip).toLowerCase().includes(term)) continue;
      const b=document.createElement('button');
      b.textContent=name;
      b.setAttribute('aria-pressed','false');
      b.onclick=(event)=>{
        if(event.isTrusted && matchMedia('(max-width:950px)').matches) {
          b.after(aside);
          requestAnimationFrame(()=>aside.scrollIntoView({block:'nearest'}));
        }
        select('#results',all('#results button').indexOf(b));
        $('#phrase').textContent='“'+name+'”';
        $('#tip').textContent=tip;
        $('#availability').textContent=win?'Windows only':'Windows · macOS · Linux X11';
      };
      $('#results').append(b);
      if(total++===0) b.click();
    }
  }
  $('#count').textContent=total?total+' command'+(total===1?'':'s'):'No matches. Try another phrase or category.';
  $('aside').hidden=!total;
}
const labels=['All',...groups.keys()];
for(const label of labels){
  const b=document.createElement('button');
  b.textContent=label;
  $('#categories').append(b);
}
choices('#categories',i=>{category=labels[i];render()});
select('#categories',0);
$('#search').oninput=render;
$('#platform').onchange=render;
render();
$('#command-browser').hidden=false;

choices('#systems',i=>{
  all('#instructions article').forEach((panel,j)=>panel.hidden=i!==j);
});
const platform=navigator.userAgentData?.platform || navigator.platform || '';
const recommended=/win/i.test(platform)?0:/mac/i.test(platform)&&navigator.maxTouchPoints<2?1:/linux x86_64/i.test(navigator.platform)&&!/Android/i.test(navigator.userAgent)?2:-1;
$('#systems').hidden=false;
all('#systems button')[Math.max(0,recommended)].click();
if(recommended>=0){
  const download=all('#instructions .pill')[recommended];
  $('#primary').title='Download for '+download.textContent.split(' · ')[0];
  $('#primary').href=download.href;
}

// Use the last known public count if GitHub is unavailable or rate limited.
const starCount = $('#stars');
function showStars(count){
  starCount.textContent=count.toLocaleString('en-US',{notation:'compact',maximumFractionDigits:1});
  starCount.title=count.toLocaleString();
  $('#github').setAttribute('aria-label','Canopy Desk on GitHub, '+starCount.title+(count===1?' star':' stars'));
}
async function refreshStars(){
  const key='canopy-stars';
  showStars(Number(starCount.textContent));
  try {
    const saved=JSON.parse(localStorage.getItem(key));
    if(Number.isSafeInteger(saved?.count) && saved.count>=0){
      showStars(saved.count);
      if(Date.now()-saved.time<3600000) return;
    }
  } catch {}
  try {
    const res=await fetch('https://api.github.com/repos/gabecodez/canopy-desk',{credentials:'omit',referrerPolicy:'no-referrer'});
    if(!res.ok) return;
    const {stargazers_count:count}=await res.json();
    if(!Number.isSafeInteger(count) || count<0) return;
    showStars(count);
    localStorage.setItem(key,JSON.stringify({count,time:Date.now()}));
  } catch {}
}
refreshStars();

const cover = $('.showcase');
const play = $('#play');
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let paused = motion.matches;
const theme = $('#theme');
const meadow = $('#meadow');
const saveData = navigator.connection?.saveData;
let inView = true;

// The poster remains behind the moving field, so the sky stays sharp and
// slow connections or blocked autoplay never leave the header empty.
function updateMeadow(){
  const variant = document.documentElement.dataset.theme === 'dark' ? 'night' : 'day';
  if(meadow.dataset.variant !== variant){
    meadow.pause();
    meadow.classList.remove('ready');
    meadow.dataset.variant = variant;
    meadow.removeAttribute('src');
    meadow.load();
  }
  if(paused || motion.matches || saveData || document.hidden || !inView){
    meadow.pause();
    return;
  }
  if(!meadow.hasAttribute('src')){
    const codec = meadow.canPlayType('video/webm; codecs="vp9"') ? 'webm' : 'mp4';
    meadow.src = 'meadow-'+variant+'.'+codec;
  }
  meadow.play().catch(()=>{}); // Autoplay is optional.
}
meadow.addEventListener('playing',()=>meadow.classList.add('ready'));
meadow.addEventListener('error',()=>meadow.classList.remove('ready'));
if('IntersectionObserver' in window){
  new IntersectionObserver(([entry])=>{
    inView=entry.isIntersecting;
    updateMeadow();
  }).observe($('header'));
}
function showTheme(value){
  applyTheme(value);
  theme.setAttribute('aria-pressed',String(value==='dark'));
  theme.title=value==='dark'?'Switch to light mode':'Switch to dark mode';
  updateMeadow();
}
theme.hidden=false;
theme.onclick=()=>{
  savedTheme=document.documentElement.dataset.theme==='dark'?'light':'dark';
  try { localStorage.setItem('canopy-theme',savedTheme); } catch {}
  showTheme(savedTheme);
};
systemTheme.addEventListener('change',event=>{
  if(!savedTheme) showTheme(event.matches?'dark':'light');
});
showTheme(document.documentElement.dataset.theme);
// Animate the single example once. The controls below it stay available.
const line=$('#response');
const words=line.textContent.split(' ');
line.replaceChildren();
words.forEach((word,i)=>{
  const span=document.createElement('span');
  span.textContent=word;
  span.style.setProperty('--i',i+3);
  line.append(span,' ');
});
if(!motion.matches) cover.classList.add('playing');
function updatePlayback(){
  play.hidden=motion.matches || Boolean(saveData);
  play.classList.toggle('paused',paused);
  play.setAttribute('aria-label',paused?'Play animation':'Pause animation');
  if(paused) cover.classList.remove('playing');
  updateMeadow();
}
play.onclick=()=>{paused=!paused;updatePlayback()};
motion.addEventListener('change',()=>{paused=motion.matches;updatePlayback()});
document.addEventListener('visibilitychange',updateMeadow);
updatePlayback();

const listen=$('#listen');
listen.disabled=false;
listen.onclick=()=>{
  const on=listen.getAttribute('aria-pressed')!=='true';
  listen.setAttribute('aria-pressed',String(on));
  $('.widget').classList.toggle('listening',on);
  $('#listen-state').textContent=on?'Listening':'Hold F8';
  $('#listen-help').textContent=on?'Click to stop':'Click to listen';
};

const controls='.seg button, .next, #listen, #results button, #reset';
const springs=new WeakMap();
document.addEventListener('click',event=>{
  if(!event.isTrusted || motion.matches) return;
  const control=event.target.closest(controls);
  if(!control?.animate) return;
  springs.get(control)?.cancel();
  const bounce=control.animate([
    {scale:'1.035 .92'},
    {scale:'.97 1.065',offset:.30},
    {scale:'1.016 .98',offset:.56},
    {scale:'.995 1.009',offset:.78},
    {scale:'1'}
  ],{duration:420,easing:'ease-out'});
  springs.set(control,bounce);
});

// A self-contained animation. The demonstration has no shopping API.
const approve=$('button.approve');
const umbrella=$('#shopping img');
const parcel=$('#delivery');
const cursor=$('#cursor');
const statusLine=$('#order-status');
let deliveryTimer;
let effects=[];
function resetDelivery(){
  clearTimeout(deliveryTimer);
  effects.forEach(effect=>effect.cancel());
  effects=[];
  cover.querySelectorAll('.confetti').forEach(piece=>piece.remove());
  cover.classList.remove('delivered');
  approve.removeAttribute('aria-disabled');
  approve.textContent='Approve';
  $('#order-label').textContent='Search for';
  statusLine.textContent='';
}
function celebrate(){
  resetDelivery();
  cover.classList.remove('playing');
  approve.setAttribute('aria-disabled','true');
  approve.textContent='Done!';
  $('#order-label').textContent='Packed';
  statusLine.textContent='Your blue umbrella is packed in the demo. No order was placed.';
  cover.classList.add('delivered');
  if(!motion.matches && !paused && typeof cursor.animate==='function'){
    const run=(el,frames,duration,delay=0)=>{
      effects.push(el.animate(frames,{duration,delay,fill:'both',easing:'ease-in-out'}));
    };
    const card=cover.getBoundingClientRect();
    const box=parcel.getBoundingClientRect();
    const start=cursor.getBoundingClientRect();
    const dx=box.left+box.width*.58-start.left, dy=box.top-start.top-start.height*.6;
    const move=(x,y,a,s=1)=>'translate('+x+'px,'+y+'px) rotate('+a+'deg) scale('+s+')';
    run(cursor,[
      {offset:0,transform:'none'},
      {offset:.07,transform:move(-9,-9,-10,.76)},
      {offset:.26,transform:move(dx*.55,dy+2,-24)},
      {offset:.38,transform:move(dx,dy,4)},
      {offset:.44,transform:move(dx+2,dy+9,12,.78)},
      {offset:.55,transform:move(dx+3,dy-15,-19,1.18)},
      {offset:.63,transform:move(dx+5,dy,14)},
      {offset:.72,transform:move(dx+14,dy-14,-12,1.06)},
      {offset:1,transform:'none'}
    ],2100);
    run(umbrella,[
      {opacity:1,transform:'none'},
      {opacity:1,transform:move(0,-10,16,1.05)},
      {opacity:0,transform:move(0,11,-18,.15)}
    ],550,350);
    run(parcel,[
      {opacity:0,transform:move(0,8,-8,.15)},
      {opacity:1,transform:move(0,-8,6,1.12)},
      {opacity:1,transform:move(0,2,-3,.96)},
      {opacity:1,transform:'none'}
    ],510,735);
    const colors=['#ff996b','#3990fc','#18b68c','#fdc34f','#b494ff','#73dfb2'];
    for(let i=0;i<32;i++){
      const piece=document.createElement('span');
      piece.className='confetti';
      const x=box.left-card.left+box.width/2,y=box.top-card.top+14;
      const vx=(Math.random()-.32)*Math.min(340,card.width*.78);
      const height=45+Math.random()*110;
      Object.assign(piece.style,{left:x+'px',top:y+'px',background:colors[i%colors.length]});
      cover.append(piece);
      const frames=Array.from({length:12},(_,j)=>{
        const t=j/11;
        return {transform:move(vx*t,height*(3.6*t*t-3.8*t),i*18+400*t),opacity:Math.min(1,(1-t)*3)};
      });
      run(piece,frames,950+Math.random()*450,870+Math.random()*120);
    }
  }
  deliveryTimer=setTimeout(resetDelivery,3800);
}
approve.hidden=false;
approve.onclick=()=>{if(!approve.hasAttribute('aria-disabled')) celebrate()};
play.addEventListener('click',resetDelivery);
motion.addEventListener('change',resetDelivery);
