// Both lenses share one small canvas and one upload of each meadow frame.
// Sample the real grass through Liquid Glass JS surface maps. Text and
// focus outlines stay in the DOM, above the optical layer.
import {renderDisplacementMap} from './vendor/liquidglass-map.js';

const vertex = `
attribute vec2 position;
varying vec2 uv;
void main(){
  uv=vec2(position.x,1.-position.y);
  gl_Position=vec4(position*2.-1.,0.,1.);
}`;
const fragment = `
precision highp float;
varying vec2 uv;
uniform sampler2D field, lens;
uniform vec2 size, pointer, origin, fieldSize;
uniform float time, primary, touch, age;
float bell(float d, float width){return exp(-d*d/(width*width));}
void main(){
  vec2 p=(uv-.5)*size;
  float r=size.y*.5;
  vec2 q=p-vec2(clamp(p.x,r-size.x*.5,size.x*.5-r),0.);
  float inset=r-length(q);
  float rim=1.-smoothstep(0.,r*.51,inset);
  vec2 normal=q/max(length(q),.001);
  vec3 map=texture2D(lens,uv).rgb;
  vec2 toPoint=uv*size-pointer;
  float wave=length(toPoint)-age*145.;
  float pulse=bell(wave,11.)*exp(-2.*max(0.,age));
  float flow=sin(time*1.3+p.x*.067+p.y*.086)+.6*sin(1.8*time-p.x*.09+p.y*.12);
  vec2 offset=(map.rg-.502)*r*1.9+flow*rim*normal*2.6;
  offset+=toPoint/max(length(toPoint),1.)*(pulse*9.+touch*4.*bell(length(toPoint),38.));
  vec2 sampleAt=(origin+uv*size+offset)/fieldSize;
  vec3 grass=texture2D(field,sampleAt).rgb;
  // Keep the moving texture but let the lens read as clear silver glass.
  float luminance=dot(grass,vec3(.2126,.7152,.0722));
  vec3 scene=mix(vec3(luminance),grass,.16);
  vec3 tint=mix(vec3(.035,.054,.105),vec3(.94,.96,1.),primary);
  vec3 c=mix(scene,tint,mix(.68,.76,primary)-rim*.31);
  // Moving sky reflections and caustics along the curved water surface.
  vec2 light=normalize(vec2(.63*sin(time*.8+primary*2.)-.36,-1.)+touch*vec2((pointer.x/size.x-.5)*2.,.32));
  float facing=dot(normal,light);
  float drift=.5+.5*cos(p.x*.044-time*1.7+flow*.3);
  float gleam=pow(max(0.,facing),7.)*(.38+drift*.62);
  float bounce=pow(max(0.,-facing),6.)*(1.-drift*.75);
  // A broad moving softbox over the top shoulder, a narrower reflected
  // streak below, and a pool of concentrated light under the pointer.
  float sunX=mix(size.x*(.44+.31*sin(time*.95+primary)),pointer.x, touch);
  float spot=bell(uv.x*size.x-sunX,size.x*.19);
  float under=bell(uv.x*size.x-(size.x-sunX),size.x*.25);
  float upper=smoothstep(-.18,.35,-normal.y);
  float edge=bell(inset-1.25-.27*flow,1.22);
  float crest=bell(inset-r*(.15+.027*flow),r*.095);
  float caustic=bell(inset-r*(.19+.042*flow),r*.155);
  c*=1.-.19*bell(inset-4.,5.);
  c+=vec3(.81,.89,1.)*(.18+.32*under+.15*bounce)*caustic*(1.-upper);
  float highlight=edge*(.37+.94*gleam+.73*bounce);
  highlight+=upper*(crest*(.14+.65*spot+.23*gleam)+.19*bell(inset,r*.44));
  highlight+=(1.-upper)*bell(inset-3.-.74*flow,1.22)*(.16+.50*under);
  highlight+=.18*pulse+max(0.,map.b-.502)*.49;
  highlight+=.44*bell(length(toPoint),31.)*touch*(.15+.85*rim);
  c=mix(c,vec3(1.),clamp(highlight,0.,.95));
  gl_FragColor=vec4(c,smoothstep(0.,.8,inset));
}`;

export function water(group, video) {
  const canvas=document.createElement('canvas');
  const gl=canvas.getContext('webgl',{alpha:true,premultipliedAlpha:false,antialias:false,depth:false});
  if(!gl) return;
  const program=gl.createProgram();
  for(const [type,source] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]]){
    const shader=gl.createShader(type);
    gl.shaderSource(shader,source);
    gl.compileShader(shader);
    gl.attachShader(program,shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if(!gl.getProgramParameter(program,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  const u={};
  for(const name of ['size','origin','fieldSize','pointer','time','primary','touch','age','field','lens']){
    u[name]=gl.getUniformLocation(program,name);
  }
  const pos=gl.getAttribLocation(program,'position');
  gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([0,0,1,0,0,1,1,1]),gl.STATIC_DRAW);
  gl.enableVertexAttribArray(pos);
  gl.vertexAttribPointer(pos,2,gl.FLOAT,false,0,0);
  function texture(){
    const tex=gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D,tex);
    for(const axis of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D,axis,gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
    return tex;
  }
  gl.uniform1i(u.field,0);
  gl.uniform1i(u.lens,1);
  const meadow=texture();
  const items=[...group.querySelectorAll('a')].map(button=>{
    const item={button,map:texture(),x:0,y:0,touch:0,hover:0,press:-5000};
    const track=e=>{
      item.x=e.clientX;item.y=e.clientY;
      item.hover=1;
    };
    button.addEventListener('pointermove',track);
    button.addEventListener('pointerdown',e=>{track(e);item.press=performance.now()});
    for(const event of ['pointerleave','pointercancel'])button.addEventListener(event,()=>item.hover=0);
    return item;
  });
  canvas.setAttribute('aria-hidden','true');
  group.prepend(canvas);
  const upload=source=>gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,source);
  let frame=0,last=-100,visible=true;
  let lastVideoFrame=-1;
  canvas.addEventListener('webglcontextlost',()=>group.classList.remove('water'));
  video.addEventListener('emptied',()=>{lastVideoFrame=-1;group.classList.remove('water')});
  function draw(now){
    if(video.paused || !visible || gl.isContextLost() || video.readyState<2){
      group.classList.remove('water');
      frame=0;
      return;
    }
    frame=requestAnimationFrame(draw);
    if(now-last<31) return;
    last=now;
    const box=canvas.getBoundingClientRect();
    const scene=video.getBoundingClientRect();
    const scale=Math.min(devicePixelRatio,2);
    const width=Math.round(box.width*scale),height=Math.round(box.height*scale);
    if(canvas.width!==width||canvas.height!==height){canvas.width=width;canvas.height=height}
    const cover=Math.max(scene.width/video.videoWidth,scene.height/video.videoHeight);
    const w=cover*video.videoWidth,h=cover*video.videoHeight;
    const x=parseFloat(getComputedStyle(video).objectPosition)/100;
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D,meadow);
    const current=video.getVideoPlaybackQuality?.().totalVideoFrames ?? video.currentTime;
    if(current!==lastVideoFrame){
      upload(video);
      lastVideoFrame=current;
    }
    gl.uniform2f(u.fieldSize,w,h);
    gl.uniform1f(u.time,now/1000);
    gl.activeTexture(gl.TEXTURE1);
    for(const item of items){
      const b=item.button;
      const rect=b.getBoundingClientRect();
      gl.bindTexture(gl.TEXTURE_2D,item.map);
      if(item.width!==b.offsetWidth || item.height!==b.offsetHeight){
        item.width=b.offsetWidth;item.height=b.offsetHeight;
        upload(renderDisplacementMap({
          width:item.width*2,height:item.height*2,radius:item.height,depth:item.height*.21,
          dome:item.height*.72,edge:.85,glow:.4,pxScale:2
        }));
      }
      gl.viewport(Math.round((rect.left-box.left)*scale),Math.round((box.bottom-rect.bottom)*scale),
        Math.round(rect.width*scale),Math.round(rect.height*scale));
      gl.uniform2f(u.size,rect.width,rect.height);
      gl.uniform2f(u.origin,rect.left-scene.left+(w-scene.width)*x,rect.top-scene.top+(h-scene.height)/2);
      gl.uniform1f(u.primary,b.id==='primary'?1:0);
      item.touch+=(item.hover-item.touch)*.22;
      gl.uniform2f(u.pointer,item.x-rect.left,item.y-rect.top);
      gl.uniform1f(u.touch,item.touch);
      gl.uniform1f(u.age,(now-item.press)/1000);
      gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
    }
    group.classList.add('water');
  }
  function start(){if(!frame && visible && !video.paused) frame=requestAnimationFrame(draw)}
  video.addEventListener('playing',start);
  if('IntersectionObserver' in window){
    new IntersectionObserver(([e])=>{visible=e.isIntersecting;start()}).observe(group);
  }
  start();
}
