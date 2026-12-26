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

  // The map only changes when the button changes size, never per video frame.
  const ctx = map.getContext('2d');
  const pixels = ctx.getImageData(0, 0, map.width, map.height);
  const data = pixels.data;
  for (let i=0; i<data.length; i+=4) {
    data[i+3] = (data[i+2]-128)*1.55;
    data[i] = data[i+1] = data[i+2] = 255;
  }
  ctx.putImageData(pixels, 0, 0);

  // Short curved highlights follow the ends of the capsule.
  ctx.scale(2, 2);
  const r = height / 2;
  ctx.lineCap = 'round';
  for (const [x, start, length, opacity] of [
    [r, 3.81, 0.73, 0.91], [r, 3.49, 0.055, 0.76], [width-r, 0.58, 0.58, 0.58]
  ]) {
    ctx.beginPath();
    ctx.arc(x, r, r*0.79, start, start+length);
    ctx.strokeStyle = 'rgba(255,255,255,'+opacity+')';
    ctx.lineWidth = Math.max(1.6, r*0.112);
    ctx.stroke();
  }
  target.style.setProperty('--reflection', 'url("'+map.toDataURL()+'")');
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
    if (!el.matches('.approve')) springButton(el);
  });
}
