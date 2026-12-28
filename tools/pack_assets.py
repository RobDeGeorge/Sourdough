import json,struct,io,base64,hashlib,numpy as np
from PIL import Image
from scipy import ndimage
P='../lib/ez/package/src/app/public/'; T='../lib/ez/t/'; out={}; geo={}
def put(k,m,q=78,**a):
    b=io.BytesIO(); m.save(b,'WEBP',quality=q,method=6,**a); out[k]='data:image/webp;base64,'+base64.b64encode(b.getvalue()).decode(); print(k,m.size,len(b.getvalue())//1024,'KB')
for k,f,s,q in [('grass',P+'grass.jpg',1024,72),('dirt',P+'dirt_color.jpg',1024,74),('dirtN',P+'dirt_normal.jpg',512,86),('pine',T+'EE.jpeg',512,78),('pineN',T+'gE.jpeg',512,86),('oak',T+'qB.jpeg',512,78),('oakN',T+'tB.jpeg',512,86),('birch',T+'pB.jpeg',512,78),('birchN',T+'XB.jpeg',256,86)]: put(k,Image.open(f).convert('RGB').resize((s,s),Image.LANCZOS),q)
for k,f in [('needles','IE.png'),('leaves','cE.png'),('gold','wE.png')]:
    a=np.array(Image.open(T+f).convert('RGBA').resize((512,512),Image.LANCZOS)); m=a[...,3]>120; i=ndimage.distance_transform_edt(~m,return_distances=False,return_indices=True); a[...,:3]=a[...,:3][i[0],i[1]]; put(k,Image.fromarray(a),80,exact=True)
for n in (1,2,3):
    b=open(P+f'rock{n}.glb','rb').read(); L=struct.unpack('<I',b[12:16])[0]; j=json.loads(b[20:20+L]); B=b[28+L:]; bv=j['bufferViews']; g=lambda i,t,c:np.frombuffer(B,t,j['accessors'][i]['count']*c,bv[j['accessors'][i]['bufferView']].get('byteOffset',0)+j['accessors'][i].get('byteOffset',0))
    R=json.load(open('rocks.json'))[str(n)]; p=np.array(R['p'],np.float32).reshape(-1,3); p=(p-(p.max(0)+p.min(0))/2)/np.ptp(p,0).max()*2; e=lambda a:base64.b64encode(a.tobytes()).decode()
    geo[f'rock{n}']=dict(p=e(np.round(p*32767).astype(np.int16)),n=e(np.round(np.clip(R['n'],-1,1)*np.float64(32767)).astype(np.int16)),u=e(np.array(R['u'],np.float32)),i=e(np.array(R['i'],np.uint16)))
    im=[B[bv[i['bufferView']]['byteOffset']:][:bv[i['bufferView']]['byteLength']] for i in j['images']]; print(n,[hashlib.md5(x).hexdigest()[:6] for x in im],[(i.get('name'),Image.open(io.BytesIO(x)).size) for i,x in zip(j['images'],im)],np.ptp(p,0))
    if n==1:
        for i,x in zip(j['images'],im): Image.open(io.BytesIO(x)).convert('RGB').save('rock_'+i.get('name','x').replace('/','_')[:20]+'.png')
        mt=j['materials'][0]; ti=lambda t:Image.open(io.BytesIO(im[j['textures'][t['index']].get('source',j['textures'][t['index']].get('extensions',{}).get('EXT_texture_webp',{}).get('source'))])).convert('RGB').resize((512,512),Image.LANCZOS); put('rock',ti(mt['pbrMetallicRoughness']['baseColorTexture']),80); put('rockN',ti(mt['normalTexture']),86)
open('../assets.js','w').write('// Photographed surfaces and scanned rock shapes from the EZ-Tree project (c) Daniel Greenheck, MIT licence.\nself.COVE_ASSETS = '+json.dumps(dict(img=out,geo=geo))+';\n')
