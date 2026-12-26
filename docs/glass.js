// @liquidglassjs/core 0.6.3 encodes the surface normals in red and green,
// and the reflected light in blue. Paint the reflection over the tint so
// it stays visible even on browsers without SVG backdrop refraction.
import { renderDisplacementMap } from './vendor/liquidglass-map.js';

import { createSpring } from './vendor/liquidglass-spring.js';

const ns = 'http://www.w3.org/2000/svg';
function node(parent, name, attributes) {
  const element = document.createElementNS(ns, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  parent.append(element);
  return element;
}

function updateLens(target, defs) {
  const width = target.offsetWidth;
  const height = target.offsetHeight;
  if (!width || !height) return;

  const map = renderDisplacementMap({
    width:width*2, height:height*2, radius:height, depth:height*0.19, pxScale:2,
    edge:0.9, glow:0.38, dome:height*0.62, specularRotation:65
  });
  const id = 'lens-'+target.dataset.lens;
  let filter = document.getElementById(id);
  if (!filter) {
    filter = node(defs, 'filter', {
      id, x:0, y:0, width:'100%', height:'100%', 'color-interpolation-filters':'sRGB'
    });
    node(filter, 'feImage', {result:'map', preserveAspectRatio:'none', width:'100%', height:'100%'});
    node(filter, 'feDisplacementMap', {
      in:'SourceGraphic', in2:'map', xChannelSelector:'R', yChannelSelector:'G', scale:24
    });
  }
  filter.firstElementChild.setAttribute('href', map.toDataURL());
  target.style.setProperty('--lens', 'url("#'+id+'")');

}

function springButton(button) {
  let hover = false;
  const spring = createSpring(0, amount => {
    button.style.transform = amount === 0 ? '' :
      'translateY('+(-3*amount)+'px) scale('+(1+amount*0.025)+','+(1+amount*0.082)+')';
  }, {stiffness:470, damping:14});
  button.addEventListener('pointerenter', event => {
    hover = event.pointerType === 'mouse';
    if (hover) spring.set(1);
  });
  button.addEventListener('pointerdown', () => spring.set(-1.35));
  button.addEventListener('pointerup', () => spring.set(hover ? 1 : 0));
  const leave = () => { hover = false; spring.set(0); };
  button.addEventListener('pointerleave', leave);
  button.addEventListener('pointercancel', leave);
  button.addEventListener('click', event => {
    if (event.detail === 0) {
      spring.snap(-1);
      spring.set(hover ? 1 : 0);
    }
  });
}

if ('ResizeObserver' in window) {
  const svg = node(document.body, 'svg', {width:0, height:0, 'aria-hidden':true, style:'position:absolute'});
  const defs = node(svg, 'defs', {});
  const observer = new ResizeObserver(entries => {
    for (const {target} of entries) updateLens(target, defs);
  });
  document.querySelectorAll('.pill, #play, #theme, .approve').forEach((el, i) => {
    el.dataset.lens = i;
    observer.observe(el);
    if(el.matches('a,button')) springButton(el);
    el.addEventListener('pointermove', e=>{
      const rect=el.getBoundingClientRect();
      el.style.setProperty('--light', (100*(e.clientX-rect.x)/rect.width)+'%');
    });
  });
}


// Leave the SVG lens in place for still posters and low-power devices.
const video=document.querySelector('#meadow');
const group=document.querySelector('.hero-actions');
const contrast=matchMedia('(prefers-reduced-transparency:reduce),(prefers-contrast:more),(forced-colors:active)');
function startWater(){
  if(contrast.matches || video.paused) return;
  video.removeEventListener('playing',startWater);
  import('./water.js?v=1').then(({water})=>water(group,video)).catch(error=>{group.classList.remove('water');console.warn('Water surface unavailable', error.message)});
}
video.addEventListener('playing',startWater);
startWater();
