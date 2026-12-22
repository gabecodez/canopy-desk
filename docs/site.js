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
numbers.forEach((word,i)=>{
  const button=document.createElement('button');
  button.textContent=i+1;
  button.onclick=()=>point(i);
  grid.append(button);
});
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

const groups={
  Pointer:{
    'show grid':'Divide your display into nine numbered areas.',
    'zoom five':'With the grid open, subdivide the middle square. Use any number from one to nine.',
    'move two':'Move to the top middle square of the grid without clicking.',
    'click two':'Click the center of square two. Use a number from one through nine.',
    'hide grid':'Dismiss the grid without clicking.',
    'click':'Click at the current pointer location.',
    'double click':'Double-click at the current pointer location.',
    'right click':'Open a context menu at the pointer.',
    'scroll down':'Scroll down over the area under the pointer.',
    'scroll up':'Scroll up over the area under the pointer.'
  },
  Writing:{
    'type hello world':'Replace “hello world” with your own text. Focus a text field first.',
    'select all':'Select the contents of the focused field or document.',
    copy:'Copy the current selection.',cut:'Cut the selection to the clipboard.',
    paste:'Insert the contents of the clipboard.',undo:'Undo the last edit.',
    redo:'Redo the last edit.',bold:'Toggle bold formatting.',italic:'Toggle italics.',
    underline:'Toggle underlining.',save:'Save the current document.',print:'Open the print dialog.',
    backspace:'Delete the selection or the preceding character.',space:'Insert a space.'
  },
  Navigation:{
    'new tab':'Open a tab in the active browser.','new window':'Ask the current app for a new window or document.',
    'address bar':'Focus the browser address bar.',find:'Search in the current document or page.',
    refresh:'Reload the current page.',back:'Navigate back.',forward:'Navigate forward.',
    'next tab':'Switch to the next tab.','switch window':'Switch to the previous window.',
    enter:'Press Return. This can submit a form.',escape:'Dismiss a menu or dialog.',
    tab:'Move focus to the next control.',home:'Send the Home key.',end:'Send the End key.',
    ...Object.fromEntries(['left','right','up','down'].map(d=>[d,'Press the '+d+' arrow key.']))
  },
  Listening:{stop:'Disarm continuous listening or dismiss the grid. Press F10 during a vision task.',
    cancel:'Stop listening between commands. F10 also cancels pending work.'}
};
const windowsOnly=['redo','back','forward','next tab','switch window'];
let category='All';
function render(){
  const aside=document.querySelector("aside");
  document.querySelector(".library").append(aside);
  const term=$('#search').value.trim().toLowerCase();
  $('#results').replaceChildren();
  let total=0;
  for(const [group,items] of Object.entries(groups)){
    if(category!=='All' && group!==category) continue;
    for(const [name,tip] of Object.entries(items)){
      const win=windowsOnly.includes(name);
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
const labels=['All',...Object.keys(groups)];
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

choices('#systems',i=>{
  all('#instructions article').forEach((panel,j)=>panel.hidden=i!==j);
  $('#portable').hidden=i===0;
});
$('#copy').onclick=async()=>{
  try{
    await navigator.clipboard.writeText($('#shell').textContent);
    $('#copy').textContent='Copied ✓';
  } catch {
    const range=document.createRange();
    range.selectNodeContents($('#shell'));
    window.getSelection().removeAllRanges();
    window.getSelection().addRange(range);
    $('#copy').textContent='Selected · use Ctrl+C or ⌘C';
  }
  setTimeout(()=>$('#copy').textContent='Copy commands',3000);
};



