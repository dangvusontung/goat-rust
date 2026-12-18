"""GOAT keeper 01. Generate Unity's pivot-local mesh and a matching editable Blender T-pose."""
from pathlib import Path
import math as m
import struct
import sys

base = Path(__file__).resolve().parents[1]
ink, teal, vermilion, orange, gold, cream = '061F2B','07504D','FE4B28','FF863A','FFD04A','FFF3D0'
skin, shade, hair = 'CB7247','8F432E','101E29'
bones = [('Hips',(0,.97,0),(0,1.05,0),-1,0),
         ('Shirt',(0,.97,0),(0,1.51,0),0,0),
         ('Head',(0,1.70,0),(0,1.84,0),1,0)]
verts, faces = [], []
def ring(rows, dye, n=16):
    """Rows ascend along local Y and contain y, x-radius, z-radius, x and z."""
    start=len(verts)
    for j,(y,w,d,x,z) in enumerate(rows):
        for k in range(n):
            a=m.tau*k/n
            verts.append(((x+w*m.sin(a),y,z+d*m.cos(a)),dye,bone))
            if j:
                i=start+(j-1)*n+k
                b=start+(j-1)*n+(k+1)%n
                faces.extend([(i,b,i+n),(b,b+n,i+n)])
    end=len(verts)-n
    for k in range(1,n-1):
        faces.extend([(start,start+k+1,start+k),(end,end+k,end+k+1)])
def oval(x,y,z,w,h,d,paint,n=12):
    ring([(y+h*m.sin(a),w*m.cos(a),d*m.cos(a),x,z)
          for a in [i*m.pi/9 for i in range(-4,5)]],paint,n)
def patch(dye,*points):
    start=len(verts)
    verts.extend((p,dye,bone) for p in points)
    for i in range(2,len(points)):
        faces.append((start,start+i-1,start+i))

bone=0
ring([(-.119,.174,.109,0,0),(-.064,.213,.138,0,0),
      (.013,.218,.145,0,0),(.076,.18,.121,0,0)],ink,24)
bone=1
torso=[(.016,.20,.145,0,0),(.058,.216,.152,0,0),(.162,.192,.131,0,0),
       (.285,.225,.141,0,0),(.412,.258,.157,0,0),(.485,.258,.142,0,0),
       (.551,.203,.111,0,0),(.585,.092,.096,0,0)]
ring(torso,vermilion,32)
ring([(.517,.089,.083,0,0),(.698,.082,.076,0,0)],skin)
ring([(.543,.126,.116,0,0),(.585,.11,.104,0,0)],ink)
ring([(.578,.113,.108,0,0),(.595,.109,.102,0,0)],gold)
def cloth(x,y,side,bias=.003):
    for lo,hi in zip(torso,torso[1:]):
        if lo[0]<=y<=hi[0]:break
    t=(y-lo[0])/(hi[0]-lo[0])
    w=lo[1]+(hi[1]-lo[1])*t
    d=lo[2]+(hi[2]-lo[2])*t
    return (x,y,side*(bias+d*m.sqrt(max(0,1-(x/w)**2))))
def strip(dye,side,p0,p1,p2,p3,steps=9,bias=.003):
    def line(a,b,t):
        return cloth(a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,side,bias)
    for j in range(steps):
        u,v=j/steps,(j+1)/steps
        quad=[line(p0,p1,u),line(p2,p3,u),line(p2,p3,v),line(p0,p1,v)]
        patch(dye,*(quad if side>0 else reversed(quad)))
for side in [-1,1]:
    for s in [-1,1]:
        # Broken diagonal chevrons leave a clear central number panel.
        for j,paint in enumerate([ink,orange,ink]):
            y=.398-j*.139
            strip(paint,side,(s*.078,y-.038),(s*.183,y+.111),
                  (s*.129,y-.017),(s*.187,y+.115))
            strip(paint,side,(s*.099,y-.081),(s*.155,y+.048),
                  (s*.113,y-.042),(s*.18,y+.066))
    # White stencil number, larger on the back.
    sc,cy=(1,.273) if side>0 else (.6,.267)
    def digit(x0,x1,y0,y1,shift=0):
        strip(cream,side,(x0*sc,cy+y0*sc),((x0+shift)*sc,cy+y1*sc),
              (x1*sc,cy+y0*sc),((x1+shift)*sc,cy+y1*sc))
    digit(-.024,.035,-.145,.145)
    digit(-.066,-.023,.062,.108,.042)
    digit(-.056,.061,-.149,-.113)
# Shoulder flash and a small gold shield.
for s in [-1,1]:
    strip(ink,-1,(s*.15,.46),(s*.114,.564),(s*.229,.472),(s*.152,.562))
    strip(gold,-1,(s*.137,.46),(s*.102,.564),(s*.153,.461),(s*.117,.565))
patch(gold,cloth(.085,.442,-1,.01),cloth(.141,.442,-1,.01),
      cloth(.134,.398,-1,.01),cloth(.11,.377,-1,.01),cloth(.088,.401,-1,.01))
bone=2
ring([(-.149,.047,.06,0,-.055),(-.121,.092,.096,0,-.03),(-.055,.112,.115,0,-.013),
      (.024,.124,.128,0,-.006),(.088,.107,.104,0,0),(.125,.058,.067,0,0)],skin,24)
oval(0,.073,.016,.132,.093,.139,hair,20)
oval(0,.005,.073,.116,.097,.076,hair,18)
for s in [-1,1]:
    oval(s*.119,-.019,.002,.02,.034,.024,skin)
    oval(s*.126,-.019,-.013,.009,.022,.009,shade,8)
    oval(s*.049,.002,-.121,.032,.010,.008,cream)
    oval(s*.044,.002,-.13,.01,.011,.006,ink)
    patch(ink,(s*.014,.013,-.14),(s*.043,.022,-.138),(s*.095,.036,-.099),(s*.07,.018,-.12))
    patch(shade,(s*.015,-.14,-.114),(s*.100,-.10,-.068),(s*.107,-.05,-.050))
patch(shade,(0,.001,-.135),(-.015,-.049,-.144),(.013,-.048,-.154))
patch(ink,(-.032,-.083,-.128),(.032,-.083,-.128),(.012,-.078,-.132))
# Brushed-back, angular quiff with an undercut.
for k in range(9):
    x=(k-4)*.026
    y=.152-abs(x)*.39
    ring([(.066,.026,.06,x,-.066),(y-.025,.032,.078,x-.009,-.056),
          (y+.026,.003,.004,x-.057,.026)],hair if k%4 else '103336',7)
for s,side in [(-1,'R'),(1,'L')]:
    x=.116*s
    bone=len(bones)
    bones.extend([('Thigh.'+side,(x,.97,0),(x,.52,0),0,0),
                  ('Shin.'+side,(x,.52,0),(x,.07,0),bone,0),
                  ('Boot.'+side,(x,.07,0),(x,.04,-.18),bone+1,0)])
    ring([(-.491,.053,.059,0,0),(-.445,.072,.079,0,0),(-.312,.089,.095,0,0),
          (-.199,.102,.108,0,0),(.02,.086,.11,0,0)],skin)
    ring([(-.30,.105,.118,0,0),(-.245,.109,.127,0,0),(-.11,.117,.135,0,0),
          (-.03,.114,.134,0,0),(.051,.086,.115,0,0)],ink)
    ring([(-.288,.107,.121,0,0),(-.269,.109,.124,0,0)],vermilion)
    patch(teal,(s*.114,-.11,-.036),(s*.086,-.21,-.083),(s*.103,-.251,-.043))
    bone+=1
    oval(0,0,0,.074,.076,.078,ink)
    ring([(-.451,.047,.054,0,0),(-.316,.055,.061,0,0),(-.174,.076,.079,0,.014),
          (-.089,.068,.073,0,.003),(.01,.059,.063,0,0)],teal)
    ring([(-.132,.075,.083,0,.011),(-.089,.072,.079,0,.002)],vermilion)
    ring([(-.126,.076,.084,0,.011),(-.115,.076,.082,0,.01)],gold)
    oval(0,-.012,-.055,.067,.079,.033,ink)
    bone+=1
    ring([(-.061,.071,.141,0,-.06),(-.033,.078,.154,0,-.065),(.004,.07,.149,0,-.058),
          (.041,.061,.10,0,-.016),(.067,.052,.06,0,0)],ink)
    ring([(-.069,.072,.149,0,-.062),(-.049,.078,.155,0,-.064)],gold)
    for j in [-1,1]:
        patch(orange,(j*.075,-.031,-.065),(j*.074,.008,-.017),(j*.066,.014,.021))
for s,side in [(-1,'R'),(1,'L')]:
    x=.235*s
    bone=len(bones)
    bones.extend([('Arm.'+side,(x,1.51,0),(x+s*.345,1.51,0),1,s),
                  ('Forearm.'+side,(x+s*.345,1.51,0),(x+s*.69,1.51,0),bone,s),
                  ('Glove.'+side,(x+s*.69,1.51,0),(x+s*.797,1.51,0),bone+1,s)])
    ring([(-.389,.045,.053,0,0),(-.335,.068,.066,0,0),(-.236,.076,.081,0,0),
          (-.115,.082,.089,0,0),(-.045,.095,.099,0,0),(.039,.076,.088,0,0),
          (.077,.024,.041,0,0)],vermilion)
    ring([(-.095,.089,.094,0,0),(-.045,.098,.101,0,0),(.041,.079,.091,0,0),
          (.079,.025,.043,0,0)],ink)
    ring([(-.121,.085,.092,0,0),(-.096,.09,.095,0,0)],gold)
    ring([(-.353,.071,.07,0,0),(-.292,.077,.079,0,0)],teal)
    bone+=1
    oval(0,0,0,.067,.067,.07,teal)
    ring([(-.297,.048,.045,0,0),(-.227,.045,.05,0,0),(-.095,.069,.074,0,0),
          (-.044,.068,.068,0,0),(.014,.056,.059,0,0)],ink)
    ring([(-.217,.052,.055,0,0),(-.194,.055,.058,0,0)],vermilion)
    ring([(-.276,.058,.060,0,0),(-.224,.055,.056,0,0)],cream)
    ring([(-.247,.061,.062,0,0),(-.232,.059,.058,0,0)],gold)
    bone+=1
    # Four padded fingers, a separate thumb, a contrast wrist strap and palm grip.
    ring([(-.039,.076,.044,0,0),(.018,.084,.052,0,0),(.066,.063,.05,0,0),
          (.091,.051,.05,0,0)],cream)
    ring([(.056,.072,.056,0,0),(.077,.066,.056,0,0)],teal)
    for k in range(4):
        x=s*(k-1.5)*.038
        length=[.097,.111,.103,.088][k]
        ring([(-length,.012,.014,x,-.012),(-length+.015,.019,.023,x,-.009),
              (-.047,.02,.035,x,0),(-.024,.019,.039,x,0)],cream,9)
    oval(-s*.075,.006,-.007,.03,.057,.031,cream)
    oval(0,.014,-.047,.045,.031,.007,gold)
    patch(ink,(-.045,.039,.047),(.042,.04,.047),(.014,-.013,.055),(-.021,-.02,.054))

assert len(bones)==15 and set(v[2] for v in verts)==set(range(15))
assert len(faces)<=15000
assert all(m.dist(p,(0,0,0))<.12 for p,_,b in verts if b in (11,14))
with (base/'Assets/Resources/Keeper.bytes').open('wb') as f:
    f.write(struct.pack('<4sii',b'GGK1',len(verts),len(faces)))
    for p,c,b in verts:f.write(struct.pack('<fff3sB',*p,bytes.fromhex(c),b))
    for tri in faces:f.write(struct.pack('<iii',*tri))
print(len(verts),'vertices',len(faces),'triangles',len(bones),'bones')
if '--blend' not in sys.argv: sys.exit()
import bpy
bpy.ops.wm.read_factory_settings(use_empty=True)
def xyz(p):return p[0],-p[2],p[1]
def rest(p,i):
    x,y,z=p
    _,(px,py,pz),_,_,s=bones[i]
    if s:x,y=-s*y,s*x
    return xyz((x+px,y+py,z+pz))
mesh=bpy.data.meshes.new('Keeper 01')
mesh.from_pydata([rest(p,b) for p,c,b in verts],[],faces)
assert not mesh.validate()
obj=bpy.data.objects.new('GOAT / Keeper',mesh)
bpy.context.collection.objects.link(obj)
palette=mesh.color_attributes.new(name='Kit',type='BYTE_COLOR',domain='POINT')
for i,(_,c,_) in enumerate(verts):palette.data[i].color_srgb=tuple(v/255 for v in bytes.fromhex(c))+(1,)
mat=bpy.data.materials.new('Poster ink')
mat.use_nodes=True
color=mat.node_tree.nodes.new('ShaderNodeVertexColor')
color.layer_name='Kit'
mat.node_tree.links.new(color.outputs['Color'],mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'])
mesh.materials.append(mat)
rig=bpy.data.objects.new('Keeper rig',bpy.data.armatures.new('Keeper'))
bpy.context.collection.objects.link(rig)
bpy.context.view_layer.objects.active=rig
bpy.ops.object.mode_set(mode='EDIT')
for name,start,end,parent,s in bones:
    b=rig.data.edit_bones.new(name)
    b.head,b.tail=xyz(start),xyz(end)
    if parent>=0:b.parent=rig.data.edit_bones[bones[parent][0]]
bpy.ops.object.mode_set(mode='OBJECT')
for i,(name,*_) in enumerate(bones):
    obj.vertex_groups.new(name=name).add([j for j,(_,_,b) in enumerate(verts) if b==i],1,'REPLACE')
obj.modifiers.new('Keeper skin','ARMATURE').object=rig
for area in bpy.context.screen.areas:
    if area.type=='VIEW_3D':
        area.spaces.active.shading.color_type='VERTEX'
        area.spaces.active.region_3d.view_distance=3.2
        area.spaces.active.region_3d.view_location=(0,0,.94)
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(base/'Art/Keeper.blend'))
