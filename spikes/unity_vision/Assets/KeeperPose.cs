using UnityEngine;

public partial class VisionPitch
{
    // Current world-space endpoints in metres. Radii are anatomical, excluding the ball.
    enum KeeperPart { Head, Torso, UpperArm, Forearm, Glove, Thigh, Shin, Foot }
    struct KeeperZone {
        public int id;
        public KeeperPart part;
        public Vector3 a,b,velocityA,velocityB;
        public float radius;
    }
    const int KeeperZoneCount=14;
    readonly KeeperZone[] poseZones=new KeeperZone[KeeperZoneCount];

    void CaptureKeeperZones(float dt){
        float hz=dt>0?1/dt:0;
        void Put(int index,KeeperPart part,Vector3 a,Vector3 b,float radius){
            ref var zone=ref poseZones[index];
            zone.velocityA=(a-zone.a)*hz;
            zone.velocityB=(b-zone.b)*hz;
            zone.id=index;zone.part=part;zone.a=a;zone.b=b;zone.radius=radius;
        }
        Put(0,KeeperPart.Head,keeperHead,keeperHead,.145f);
        var spine=neck-hips;
        Put(1,KeeperPart.Torso,hips+spine*.08f,neck-spine*.12f,.176f);
        for(int i=0;i<4;i++){
            bool leg=i<2;
            int k=2+3*i;
            Put(k,leg?KeeperPart.Thigh:KeeperPart.UpperArm,roots[i],joints[i],leg?.091f:.074f);
            Put(k+1,leg?KeeperPart.Shin:KeeperPart.Forearm,joints[i],ends[i],leg?.068f:.061f);
            Vector3 toe=leg?KeeperFootRotation(i)*Vector3.back*.117f:Vector3.zero;
            Put(k+2,leg?KeeperPart.Foot:KeeperPart.Glove,ends[i],ends[i]+toe,leg?.077f:.112f);
        }
    }

    int GetKeeperZones(KeeperZone[] buffer){
        if(!keeperOn)return 0;
        System.Array.Copy(poseZones,buffer,KeeperZoneCount);
        return KeeperZoneCount;
    }
}
