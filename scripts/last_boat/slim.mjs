import {NodeIO} from '@gltf-transform/core';import {ALL_EXTENSIONS} from '@gltf-transform/extensions';
import {dedup,prune,flatten,join,weld,simplify,dequantize,getBounds,palette,unpartition} from '@gltf-transform/functions';
import {MeshoptSimplifier,MeshoptDecoder} from 'meshoptimizer';import draco from 'draco3dgltf';import sharp from 'sharp';
const [,,src,dst,want,px]=process.argv;
await MeshoptSimplifier.ready;await MeshoptDecoder.ready;
const io=new NodeIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({'meshopt.decoder':MeshoptDecoder,'draco3d.decoder':await draco.createDecoderModule()});
const doc=await io.read(src);const r=doc.getRoot();
const exts=r.listExtensionsUsed().map(e=>e.extensionName);
const tri=()=>r.listMeshes().flatMap(m=>m.listPrimitives()).reduce((n,p)=>n+(p.getIndices()?.getCount()??p.getAttribute('POSITION').getCount())/3,0);
// no texture budget spent on what cannot be seen at this size
const seen=new Map();
for(const m of r.listMaterials())for(const [t,k] of [[m.getBaseColorTexture(),m.getAlphaMode()==='OPAQUE'?'c':'a'],[m.getNormalTexture(),'n'],[m.getMetallicRoughnessTexture(),'m'],[m.getOcclusionTexture(),'m'],[m.getEmissiveTexture(),'e']])if(t&&seen.get(t)!=='a')seen.set(t,k);
const n0=tri();
await doc.transform(dequantize(),dedup(),flatten(),join({keepNamed:false}),weld());
for(let e=0.002;tri()>want&&e<0.2;e*=2.2)await doc.transform(simplify({simplifier:MeshoptSimplifier,ratio:Math.max(0.01,want/tri()),error:e}));
await doc.transform(prune());
for(const t of r.listTextures()){const k=seen.get(t);const s=k==='c'||k==='a'?+px:k==='n'?Math.min(px,1024):px/2;
 let i=sharp(Buffer.from(t.getImage())).resize(s,s,{fit:'inside',withoutEnlargement:true});
 if(k==='a'){t.setImage(await i.png({compressionLevel:9,palette:true,quality:90}).toBuffer()).setMimeType('image/png')}
 else t.setImage(await i.removeAlpha().jpeg({quality:k==='n'?88:84,chromaSubsampling:k==='c'?'4:2:0':'4:4:4'}).toBuffer()).setMimeType('image/jpeg');
 t.setURI('')}
const b=getBounds(r.listScenes()[0]);
await io.write(dst,doc);
import fs from 'fs';
console.log(dst.split('/').pop().padEnd(18),Math.round(n0),'->',Math.round(tri()),'prims',r.listMeshes().flatMap(m=>m.listPrimitives()).length,'mats',r.listMaterials().length,'tex',r.listTextures().length,(fs.statSync(dst).size/1e6).toFixed(2)+'MB','min',b.min.map(v=>v.toFixed(2)).join(),'max',b.max.map(v=>v.toFixed(2)).join(),exts.join(' '),[...new Set(r.listMaterials().map(m=>m.getAlphaMode()+(m.getEmissiveTexture()||m.getEmissiveFactor().some(v=>v)?'E':'')))].join());
