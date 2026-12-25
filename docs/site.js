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
  $('#primary').textContent=download.textContent;
  $('#primary').href=download.href;
}
