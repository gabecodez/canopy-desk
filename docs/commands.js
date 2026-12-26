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
  groups.set(section.querySelector('h2').textContent, commands);
}
let category='All';
const aside = $('.library aside');
function render(){
  $('.library').append(aside);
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
  aside.hidden=!total;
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

if (location.hash !== '#reference') $('#reference').open = false;
