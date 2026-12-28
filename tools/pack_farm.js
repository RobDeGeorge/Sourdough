// Trims, simplifies and compresses the CC0/MIT source models for the farm into farm_models.js.
const fs=require('fs'),sharp=require('./mo/node_modules/sharp'),{load}=require('./glb.js');const OUT=process.env.OUT||'/home/user/sound-engine/';
const b64=t=>Buffer.from(t.buffer,t.byteOffset,t.byteLength).toString('base64'),uri=async(b,s,q,flip)=>'data:image/webp;base64,'+(await sharp(b).resize(s,s,{kernel:'lanczos3'}).webp({quality:q}).toBuffer()).toString('base64');
(async()=>{const {MeshoptSimplifier:S}=await import('./mo/node_modules/meshoptimizer/index.js').catch(()=>import('./mo/node_modules/meshoptimizer/meshopt_simplifier.js'));await S.ready;
const luma=c=>.3*c[0]+.59*c[1]+.11*c[2],sat=c=>Math.max(...c)-Math.min(...c);
async function pick(m){const {data,info}=await sharp(m.map).removeAlpha().raw().toBuffer({resolveWithObject:true});return v=>{const x=Math.min(info.width-1,m.u[v*2]*info.width|0),y=Math.min(info.height-1,m.u[v*2+1]*info.height|0),o=(y*info.width+x)*3;return [data[o],data[o+1],data[o+2]]}}
function build(m,ix,tris,err){const N=m.p.length/3,at=new Float32Array(N*5);for(let i=0;i<N;i++){at.set([m.n[i*3],m.n[i*3+1],m.n[i*3+2],m.u[i*2],m.u[i*2+1]],i*5)}let I=Uint32Array.from(ix),e=0;if(I.length/3>tris)[I,e]=S.simplifyWithAttributes(I,m.p,3,at,5,[.5,.5,.5,.6,.6],null,tris*3,err,[]);
 const mp=new Map(),p=[],n=[],u=[],o=[];for(const v of I){let k=mp.get(v);if(k===undefined){k=mp.size;mp.set(v,k);p.push(m.p[v*3],m.p[v*3+1],m.p[v*3+2]);n.push(m.n[v*3],m.n[v*3+1],m.n[v*3+2],0);u.push(m.u[v*2],m.u[v*2+1])}o.push(k)}
 return {p:b64(Int16Array.from(p,x=>Math.round(x*32767))),n:b64(Int8Array.from(n,x=>Math.round(Math.max(-1,Math.min(1,x))*127))),u:b64(Uint16Array.from(u,x=>Math.round(Math.max(0,Math.min(1,x))*65535))),i:b64(Uint16Array.from(o)),t:I.length/3,e,v:mp.size};}
async function model(file,o={}){const m=await load('glb/'+file+'.glb');let ix=m.i;const cen=i=>[0,1,2].map(a=>(m.p[ix[i]*3+a]+m.p[ix[i+1]*3+a]+m.p[ix[i+2]*3+a])/3);let parts={g:[]};const col=(o.cut||o.part)&&await pick(m);let gone=0;
 for(let i=0;i<ix.length;i+=3){const c=cen(i);if(o.cut&&o.cut(c,col(ix[i]))){gone++;continue}(parts[o.part?o.part(c,col(ix[i])):'g']||=[]).push(ix[i],ix[i+1],ix[i+2])}
 const r={};for(const k in parts)if(parts[k].length)r[k]=build(m,parts[k],Math.round((o.tris||7000)*parts[k].length/(ix.length-gone*3)),o.err||.02);
 r.map=await uri(m.map,o.size||1024,o.q||80);r.nrm=await uri(m.nrm,o.nsize||512,82);if(o.orm!==0)r.orm=await uri(m.orm,o.osize||256,75);console.log(file,'cut',gone,Object.keys(parts).filter(k=>r[k]).map(k=>k+':'+r[k].t+'t/'+r[k].v+'v e'+r[k].e.toFixed(4)).join(' '),(JSON.stringify(r).length/1024|0)+'KB');return r;}
const pale=(c,y)=>luma(c)>150&&sat(c)<40;
const W=(n,m,note)=>{fs.writeFileSync(OUT+n,`/* ${note} */\nself.${n==='props.js'?'COVE_PROPS':'COVE_CREATURES'}=${JSON.stringify(m)};\n`);console.log(n,(fs.statSync(OUT+n).size/1048576).toFixed(2)+'MB')};
const L=[
 ['holstein','Holstein_Cow',{tris:9000,size:1024}],['jersey','Brown_Jersey_Cow',{tris:8000,size:768}],['calf','Calf',{tris:6500,size:768}],
 ['sheep','White_Sheep',{tris:6500,size:512}],['blackface','Black-Faced_Sheep',{tris:6500,size:512}],['ram','Merino_Sheep',{tris:7000,size:512}],
 ['pig','Pink_Pig',{tris:7000,size:768}],['rooster','Rooster',{tris:7500,size:768}],['hen1','Brown_Hen',{tris:5000,size:512}],['hen2','Rhode_Island_Red_Chicken',{tris:5000,size:512}],['hen3','White_Hen',{tris:5000,size:512}],
 ['dog','Border_Collie_Dog',{tris:8000,size:768}],['cat','Calico_Cat',{tris:7000,size:768}],['crow','Black_Crow',{tris:5500,size:512}],['bee','Honey_Bee',{tris:3000,size:256,nsize:128}],
 ['barn','Red_Wooden_Barn',{tris:15000,size:1536,nsize:1024,err:.01}],['silo','Grain_Silo',{tris:5000,size:768}],['house','Wooden_Farmhouse',{tris:15000,size:1024,err:.01}],['church','Old_Stone_Church',{tris:9000,size:768}],
 ['mill','Metal_Farm_Windmill',{tris:16000,size:768,err:.006,part:p=>p[1]>.36&&p[2]>.075?'wheel':'g'}],['tractor','Vintage_Farm_Tractor',{tris:16000,size:1024,err:.008}],
 ['bale','Hay_Bale',{tris:3000,size:768}],['hive','Wooden_Beehive_Box',{tris:5000,size:512}],['scare','Garden_Scarecrow',{tris:8000,size:768}],['fence','Wooden_Post_and_Rail_Fence',{tris:1500,size:768,err:.06}],['barrel','Wooden_Rain_Barrel',{tris:3500,size:512}],['bucket','Galvanized_Metal_Bucket',{tris:3000,size:512,nsize:256}]];
const c={};for(const [k,f,o] of L)c[k]=await model(f,{q:78,...o});
fs.writeFileSync(OUT+'farm_models.js','/* Farm animals, buildings and tools: CC0 models from Mint (mint.gg), trimmed and simplified. */\nself.COVE_FARM='+JSON.stringify(c)+';\n');console.log((fs.statSync(OUT+'farm_models.js').size/1048576).toFixed(2)+'MB')})();
