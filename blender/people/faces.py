import bpy, sys, math, os, mathutils
A=sys.argv[sys.argv.index('--')+1:]; out=A[0]
def find(n):
    for r,_,f in os.walk('.'):
        if n in f: return os.path.join(r,n)
bpy.ops.wm.read_factory_settings(use_empty=True)
S=bpy.context.scene
def load(n):
    before=set(S.objects); bpy.ops.import_scene.gltf(filepath=os.path.abspath(find(n+'.glb'))); return [o for o in S.objects if o not in before]
who={n:load(n) for n in('mara','fisher','sailor')}; tops=load('tops')
STY={'mara':('Hair_Long',None,('Top_Gansey',),(96,75,59)),'fisher':('Hair_Swept','Beard_Full',('Top_Oilskin',),(196,192,186)),'sailor':('Hair_Curls','Beard_Short',('Top_Shirt','Top_Waistcoat'),(34,29,26))}
lin=lambda v:(v/255/12.92 if v/255<=.04045 else ((v/255+.055)/1.055)**2.4)
def dye(o,c):
    m=o.data.materials[0].copy(); o.data.materials[0]=m; t=m.node_tree; b=next(n for n in t.nodes if n.type=='BSDF_PRINCIPLED'); inp=b.inputs['Base Color']
    x=t.nodes.new('ShaderNodeVectorMath'); x.operation='MULTIPLY'; x.inputs[1].default_value=c
    if inp.links: t.links.new(inp.links[0].from_socket,x.inputs[0])
    else: a=t.nodes.new('ShaderNodeVertexColor'); a.layer_name=o.data.color_attributes[0].name; t.links.new(a.outputs[0],x.inputs[0])
    t.links.new(x.outputs[0],inp)
base=lambda o:o.name.split('.')[0]
S.render.engine='CYCLES'; S.cycles.samples=96; S.cycles.use_denoising=False
S.render.resolution_x=S.render.resolution_y=320; S.render.film_transparent=False
S.view_settings.view_transform='AgX'
w=bpy.data.worlds.new('w'); S.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.0085,.0068,.0105,1)
def aim(o,to): o.rotation_euler=(mathutils.Vector(to)-o.location).to_track_quat('-Z','Y').to_euler()
for (x,y,z),c,e in [((.75,2.05,-1.0),(1,.8,.6),34),((-1,1.55,-.9),(.55,.7,1),9),((-.55,2.0,.85),(1,.62,.3),30),((.7,1.8,.8),(1,.66,.36),16)]:
    d=bpy.data.lights.new('l','POINT'); d.energy=e; d.color=c; d.shadow_soft_size=.1
    o=bpy.data.objects.new('l',d); o.location=(x,-z,y); S.collection.objects.link(o)
cd=bpy.data.cameras.new('c'); cam=bpy.data.objects.new('c',cd); S.collection.objects.link(cam); S.camera=cam; cd.sensor_fit='VERTICAL'
def shot(name,turn,fov,at,frm):
    a=turn; cam.location=(math.sin(-a)*frm[1],math.cos(a)*frm[1],frm[0]); aim(cam,(0,0,at)); cd.angle=math.radians(fov)
    S.render.filepath=os.path.join(out,name+'.png'); bpy.ops.render.render(write_still=True)
for n,(hair,beard,top,tone) in STY.items():
    c=[lin(v)/h for v,h in zip(tone,(.115,.07,.045))]
    for k,m in who.items():
        for o in m:
            b=base(o); on=k==n and (b in('Head','Eye_0','Eye_1','Lashes',hair,beard)); o.hide_render=not on
            if on and b in(hair,beard): dye(o,c)
    for o in tops: o.hide_render=base(o) not in top
    shot(n,0.0,17.5,1.585,(1.60,1.25)); shot(n+'-large',0.25,27,1.475,(1.52,1.25))
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out,'tiles.blend')); bpy.ops.export_scene.gltf(filepath=os.path.join(out,'tiles.glb'))
