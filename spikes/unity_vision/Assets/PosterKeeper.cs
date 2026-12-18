using System.IO;
using UnityEngine;

public partial class VisionPitch
{
    // Art/keeper.py stores each vertex in metres relative to its pivot.
    // The procedural pose is authoritative, including when seeking in a replay.
    Transform[] kitBones;
    void MakePosterKeeper(){
        using var data=new BinaryReader(new MemoryStream(Resources.Load<TextAsset>("Keeper").bytes));
        if(data.ReadUInt32()!=0x314B4747)throw new InvalidDataException("Invalid keeper kit");
        int count=data.ReadInt32(),triangles=data.ReadInt32();
        string[] parts={"Hips","Shirt","Head","Thigh.R","Shin.R","Boot.R",
            "Thigh.L","Shin.L","Boot.L","Arm.R","Forearm.R","Glove.R","Arm.L","Forearm.L","Glove.L"};
        kitBones=new Transform[parts.Length];
        var binds=new Matrix4x4[parts.Length];
        for(int i=0;i<parts.Length;i++){
            kitBones[i]=Group(parts[i],keeper,Vector3.zero);
            binds[i]=Matrix4x4.identity;
        }
        var vertices=new Vector3[count];
        var colors=new Color32[count];
        var weights=new BoneWeight[count];
        var indices=new int[triangles*3];
        for(int i=0;i<count;i++){
            vertices[i]=new Vector3(data.ReadSingle(),data.ReadSingle(),data.ReadSingle());
            colors[i]=new Color32(data.ReadByte(),data.ReadByte(),data.ReadByte(),255);
            weights[i]=new BoneWeight{boneIndex0=data.ReadByte(),weight0=1};
        }
        for(int i=0;i<indices.Length;i++)indices[i]=data.ReadInt32();
        var mesh=new Mesh{name="GOAT / Keeper 01",vertices=vertices,colors32=colors,
            triangles=indices,bindposes=binds,boneWeights=weights};
        mesh.RecalculateNormals();
        var kit=keeper.gameObject.AddComponent<SkinnedMeshRenderer>();
        kit.updateWhenOffscreen=true;
        kit.sharedMesh=mesh;kit.bones=kitBones;kit.rootBone=kitBones[0];
        kit.localBounds=new Bounds(Vector3.zero,Vector3.one*3.6f);
        kit.sharedMaterial=new Material(Resources.Load<Shader>("Poster"));
    }
    static Quaternion KitSegment(Vector3 axis,Quaternion tilt){
        // Stand upright in the bind pose, then swing the local down axis to the next joint.
        return Quaternion.FromToRotation(tilt*Vector3.down,axis)*tilt;
    }
    void SyncPosterKeeper(){
        kitBones[0].SetPositionAndRotation(hips,keeperTilt);
        kitBones[1].SetPositionAndRotation(neck-keeperTilt*Vector3.up*.54f,keeperTilt);
        kitBones[2].SetPositionAndRotation(keeperHead,Quaternion.Slerp(Quaternion.identity,keeperTilt,.76f));
        for(int i=0;i<4;i++){
            int index=3+i*3;
            var upperPose=KitSegment(joints[i]-roots[i],keeperTilt);
            var lowerPose=KitSegment(ends[i]-joints[i],keeperTilt);
            kitBones[index].SetPositionAndRotation(roots[i],upperPose);
            kitBones[index+1].SetPositionAndRotation(joints[i],lowerPose);
            var extremity=i<2
                ?KeeperFootRotation(i)
                :lowerPose;
            kitBones[index+2].SetPositionAndRotation(ends[i],extremity);
        }
    }
}
