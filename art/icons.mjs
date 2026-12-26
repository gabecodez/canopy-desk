// Run node art/icons.mjs from the repository root with Inkscape installed.
// Rasterize the shared SVG directly at each target resolution.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
const images = new Map();
function png(size) {
  if (!images.has(size)) {
    images.set(size, execFileSync('inkscape', ['docs/mark.svg', '-w', String(size), '--export-type=png', '--export-filename=-']));
  }
  return images.get(size);
}
writeFileSync('desktop/assets/canopy.png',png(256));

const sizes = [16,24,32,48,64,128,256];
const dir = Buffer.alloc(6+16*sizes.length);
dir.writeUInt16LE(1,2);
dir.writeUInt16LE(sizes.length,4);
let offset=dir.length;
for (const [i,size] of sizes.entries()) {
  const entry=6+16*i;
  dir[entry]=dir[entry+1]=size%256;
  dir.writeUInt16LE(1,entry+4);
  dir.writeUInt16LE(32,entry+6);
  dir.writeUInt32LE(png(size).length,entry+8);
  dir.writeUInt32LE(offset,entry+12);
  offset+=png(size).length;
}
writeFileSync('desktop/assets/canopy.ico',Buffer.concat([dir,...sizes.map(png)]));

function chunk(name,bytes) {
  const header=Buffer.alloc(8);
  header.write(name);
  header.writeUInt32BE(8+bytes.length,4);
  return Buffer.concat([header,bytes]);
}
const types={icp4:16,icp5:32,icp6:64,ic07:128,ic08:256,ic09:512,ic10:1024,ic11:32,ic12:64,ic13:256,ic14:512};
const icons=Object.entries(types).map(([type,size])=>chunk(type,png(size)));
const toc=chunk('TOC ',Buffer.concat(icons.map(data=>data.subarray(0,8))));
writeFileSync('desktop/assets/canopy.icns',chunk('icns',Buffer.concat([toc,...icons])));
