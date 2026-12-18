using UnityEngine;
using System.IO;
public partial class VisionPitch {
    void PosterPlayer(Transform body){
        // Same bind pose and bone order as Art/striker.py. One draw for the entire kit.
        chest=Group("Spine",body,Vector3.up*.93f);
        var bones=new Transform[10];
        bones[0]=body;bones[1]=chest;
        for(int i=0;i<4;i++){
            bool leg=i<2;
            var pivot=new Vector3((i%2*2-1)*(leg?.108f:.222f),leg?.93f:.435f,0);
            var root=limbs[0,i]=Group(leg?"Hip":"Shoulder",leg?body:chest,pivot);
            bones[2+i*2]=root;
            bones[3+i*2]=jointsOutfield[0,i]=Group(leg?"Knee":"Elbow",root,Vector3.down*(leg?.435f:.292f));
        }
        var bind=new Matrix4x4[bones.Length];
        for(int i=0;i<bones.Length;i++)bind[i]=bones[i].worldToLocalMatrix*body.localToWorldMatrix;
        using var file=new BinaryReader(new MemoryStream(Resources.Load<TextAsset>("Striker").bytes));
        int count=file.ReadInt32();
        var triangles=new int[file.ReadInt32()*3];
        var vertices=new Vector3[count];var colors=new Color32[count];var weights=new BoneWeight[count];
        for(int i=0;i<count;i++){
            vertices[i]=new Vector3(file.ReadSingle(),file.ReadSingle(),file.ReadSingle());
            colors[i]=new Color32(file.ReadByte(),file.ReadByte(),file.ReadByte(),255);
            weights[i]=new BoneWeight{boneIndex0=file.ReadByte(),weight0=1};
        }
        for(int i=0;i<triangles.Length;i++)triangles[i]=file.ReadInt32();
        var mesh=new Mesh{name="GOAT / A",vertices=vertices,colors32=colors,triangles=triangles,bindposes=bind,boneWeights=weights};
        mesh.RecalculateNormals();
        var skin=body.gameObject.AddComponent<SkinnedMeshRenderer>();
        skin.bones=bones;skin.rootBone=body;skin.sharedMesh=mesh;
        skin.localBounds=new Bounds(Vector3.up,new Vector3(3,3,3));
        skin.sharedMaterial=new Material(Resources.Load<Shader>("Poster"));
    }
}
