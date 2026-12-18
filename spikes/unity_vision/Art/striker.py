"""Generate the A kit, shared Blender rig and Unity mesh in metres."""
import math as m
from pathlib import Path
import struct
import sys

base = Path(__file__).resolve().parents[1]
verts, faces = [], []
ink, teal, dark, sun, skin, cream = '06252C','08756B','063B3D','FFDA60','F89E68','FFF2C9'
bones = [('Pelvis',(0,.93,0),(0,1.03,0),-1),('Spine',(0,.93,0),(0,1.48,0),0)]
def point(x,y,z):
    verts.append(((x,y,z),color,bone))
    return len(verts)-1
def band(rows, paint, n=20):
    global color
    color=paint
    start=len(verts)
    for j,(y,w,d,x,z) in enumerate(rows):
        for k in range(n):
            a=k*2*m.pi/n
            point(x+w*m.sin(a),y,z+d*m.cos(a))
            if j:
                i=start+(j-1)*n+k
                b=start+(j-1)*n+(k+1)%n
                faces.extend([(i,b,i+n),(b,b+n,i+n)])
    end=len(verts)-n
    for k in range(1,n-1):
        faces.extend([(start,start+k+1,start+k),(end,end+k,end+k+1)])
def oval(x,y,z,w,h,d,paint,n=16):
    band([(y+h*m.sin(a),w*m.cos(a),d*m.cos(a),x,z)
          for a in [i*m.pi/10 for i in range(-5,6)]],paint,n)
def patch(paint,*points):
    global color
    color=paint
    ids=[point(*p) for p in points]
    for k in range(2,len(ids)):
        faces.append((ids[0],ids[k-1],ids[k]))
bone=0
band([(.82,.185,.124,0,0),(.9,.204,.138,0,0),(.99,.182,.115,0,0)],ink)
bone=1
torso=[(.936,.199,.14,0,0),(.982,.206,.146,0,0),(1.08,.18,.126,0,0),
       (1.245,.218,.145,0,0),(1.36,.242,.143,0,0),(1.415,.212,.112,0,0),(1.459,.095,.092,0,0)]
band(torso,teal,32)
# Swept lightning cutouts on both sides. Follow the shirt surface in narrow strips.
for side in (-1,1):
    for b in (-.25,-.10,.05,.2):
        for j in range(24):
            def edge(step,right):
                u=step/24
                y=.97+.427*u
                x=b+.178*u+(.013+.063*(1-u))*right-(.041 if 9<=step<=12 else 0)
                for lo,hi in zip(torso,torso[1:]):
                    if lo[0]<=y<=hi[0]: break
                f=(y-lo[0])/(hi[0]-lo[0])
                w=lo[1]+(hi[1]-lo[1])*f
                d=lo[2]+(hi[2]-lo[2])*f
                x=max(-w*.94,min(x,w*.94))
                return x,y,side*(.006+d*m.sqrt(1-(x/w)**2))
            patch(ink,edge(j,0),edge(j,1),edge(j+1,1),edge(j+1,0))
band([(1.4,.082,.082,0,0),(1.57,.076,.071,0,.015)],skin)
band([(1.42,.122,.108,0,0),(1.452,.11,.101,0,0)],sun)
band([(1.495,.043,.065,0,.055),(1.534,.09,.099,0,.029),(1.61,.122,.127,0,.017),
      (1.716,.121,.125,0,.01),(1.777,.083,.095,0,0)],skin,24)
oval(0,1.712,-.016,.141,.116,.153,ink,24)
oval(0,1.65,-.075,.118,.108,.079,ink)
for s in (-1,1):
    oval(.119*s,1.615,.002,.023,.039,.021,skin)
    oval(.049*s,1.64,.133,.031,.009,.006,cream)
    oval(.045*s,1.641,.139,.009,.01,.004,ink)
    patch(ink,(.014*s,1.653,.15),(.094*s,1.68,.116),(.052*s,1.659,.142))
patch(ink,(-.031,1.551,.133),(.03,1.551,.133),(.008,1.546,.134))
patch('C6583C',(0,1.63,.145),(-.014,1.59,.154),(.012,1.589,.161))
for j in range(20):
    a=j*2*m.pi/20
    x,z=m.sin(a),m.cos(a)
    y=1.693+.034*z+.012*m.sin(7*a)
    band([(y,.034,.042,x*.098,z*.112),(y+.062,.038,.047,x*.112,z*.121),
          (y+.022+.042*m.sin(5*a),.001,.001,x*.161-.036,z*.163)],ink,7)
for i in range(8):
    x=.029*(i-3)
    band([(1.766,.044,.084,x,0),(1.813,.032,.059,x-.021,-.01),
          (1.838+.017*m.sin(5*i),.001,.001,x-.085,-.024)],ink,8)
for s,side in [(-1,'L'),(1,'R')]:
    x=s*.108
    bone=len(bones)
    bones.extend([('Thigh.'+side,(x,.93,0),(x,.495,0),0),('Shin.'+side,(x,.495,0),(x,.063,0),bone)])
    band([(.453,.054,.057,x,0),(.5,.07,.078,x,0),(.67,.09,.097,x,0),(.82,.098,.115,x,0)],skin)
    band([(.649,.109,.121,x,0),(.71,.104,.117,x,0),(.879,.107,.133,x,0),(.95,.086,.115,x,0)],ink)
    band([(.65,.11,.122,x,0),(.666,.11,.122,x,0)],teal)
    bone+=1
    oval(x,.49,0,.07,.074,.074,skin)
    band([(.062,.048,.05,x,0),(.18,.052,.061,x,0),(.305,.073,.08,x,-.014),(.415,.066,.072,x,0),(.49,.056,.059,x,0)],cream)
    band([(.382,.07,.076,x,0),(.436,.067,.074,x,0)],teal)
    band([(.39,.071,.077,x,0),(.4,.071,.077,x,0)],sun)
    band([(.009,.076,.152,x,.063),(.053,.077,.154,x,.063),(.091,.063,.114,x,.034),(.135,.053,.054,x,0)],ink)
    band([(.01,.077,.153,x,.063),(.028,.078,.155,x,.063)],sun)
for s,side in [(-1,'L'),(1,'R')]:
    x=s*.222
    bone=len(bones)
    bones.extend([('Arm.'+side,(x,1.365,0),(x,1.073,0),1),('Forearm.'+side,(x,1.073,0),(x,.75,0),bone)])
    band([(1.035,.046,.05,x,0),(1.09,.057,.061,x,0),(1.23,.071,.076,x,0),(1.34,.069,.076,x,0)],skin)
    band([(1.18,.086,.093,x,0),(1.31,.091,.092,x,0),(1.386,.079,.081,x,0),(1.422,.042,.044,x-.025*s,0)],teal)
    band([(1.184,.087,.095,x,0),(1.204,.088,.096,x,0)],sun)
    bone+=1
    band([(.819,.036,.041,x,0),(.98,.058,.059,x,0),(1.07,.055,.059,x,0),(1.107,.04,.042,x,0)],skin)
    oval(x,.776,0,.043,.081,.048,skin)
    oval(x-.032*s,.79,.019,.02,.046,.023,skin,10)

with (base/'Assets/Resources/Striker.bytes').open('wb') as out:
    out.write(struct.pack('<ii',len(verts),len(faces)))
    for p,c,b in verts: out.write(struct.pack('<fff3sB',*p,bytes.fromhex(c),b))
    for f in faces: out.write(struct.pack('<iii',*f))
print(len(verts),len(faces))
if '--blend' not in sys.argv: sys.exit()
import bpy
bpy.ops.wm.read_factory_settings(use_empty=True)
def xyz(p): return p[0],-p[2],p[1]
mesh=bpy.data.meshes.new('GOAT A')
mesh.from_pydata([xyz(p) for p,c,b in verts],[],faces)
obj=bpy.data.objects.new('Striker',mesh)
bpy.context.collection.objects.link(obj)
colors=sorted(set(c for p,c,b in verts))
for c in colors:
    mat=bpy.data.materials.new(c)
    mat.diffuse_color=tuple((v/255)**2.2 for v in bytes.fromhex(c))+(1,)
    mesh.materials.append(mat)
for poly in mesh.polygons: poly.material_index=colors.index(verts[poly.vertices[0]][1])
rig=bpy.data.objects.new('Striker rig',bpy.data.armatures.new('GOAT'))
bpy.context.collection.objects.link(rig)
bpy.context.view_layer.objects.active=rig
bpy.ops.object.mode_set(mode='EDIT')
for name,start,end,parent in bones:
    b=rig.data.edit_bones.new(name)
    b.head,b.tail=xyz(start),xyz(end)
    if parent>=0: b.parent=rig.data.edit_bones[bones[parent][0]]
bpy.ops.object.mode_set(mode='OBJECT')
for i,(name,*_) in enumerate(bones):
    obj.vertex_groups.new(name=name).add([j for j,(_,_,b) in enumerate(verts) if b==i],1,'REPLACE')
obj.modifiers.new('Skin','ARMATURE').object=rig
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(base/'Art/Striker.blend'))
