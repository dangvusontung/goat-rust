using UnityEngine;

public partial class VisionPitch
{
    readonly KeeperZone[] shotZones=new KeeperZone[KeeperZoneCount];
    float keeperHitTime=-1;
    Vector3 keeperHitPoint;
    bool keeperCaught;

    struct KeeperHit {
        public KeeperPart part;
        public float fraction;
        public Vector3 point,normal,velocity;
    }

    static Vector3 ZoneCenter(Vector3 p,Vector3 a,Vector3 b,out float along){
        var axis=b-a;
        along=Mathf.Clamp01(Vector3.Dot(p-a,axis)/Mathf.Max(1e-8f,axis.sqrMagnitude));
        return a+along*axis;
    }

    // End-of-step endpoints, with linear motion over this physics tick.
    // The faster endpoint bounds how quickly the relative gap can close.
    bool SweepZone(Vector3 start,Vector3 end,KeeperZone zone,float dt,
                          float until,out KeeperHit hit){
        hit=default;
        var travel=end-start;
        var da=zone.velocityA*dt;
        var db=zone.velocityB*dt;
        float bound=Mathf.Max((travel-da).magnitude,(travel-db).magnitude);
        float t=0;
        for(int i=0;i<24 && t<=until;i++){
            var center=start+t*travel;
            var axis=ZoneCenter(center,zone.a+(t-1)*da,zone.b+(t-1)*db,out float along);
            var offset=center-axis;
            float gap=offset.magnitude-zone.radius-Radius;
            if(gap<=.0001f){
                var motion=Vector3.Lerp(zone.velocityA,zone.velocityB,along);
                var relative=travel-motion*dt;
                var normal=offset.sqrMagnitude>1e-10f?offset.normalized:-relative.normalized;
                if(Vector3.Dot(relative,normal)>=0)return false;
                hit=new KeeperHit{part=zone.part,fraction=t,normal=normal,
                    point=axis+normal*zone.radius,velocity=motion};
                return true;
            }
            if(bound<1e-7f)return false;
            t+=gap/bound;
        }
        return false;
    }

    float FrameContact(Vector3 start,Vector3 end,out string result){
        result=null;
        float first=1;
        if(Mathf.Max(start.z,end.z)<GoalZ-Radius-.061f)return first;
        for(int i=-1;i<=1;i++){
            float x=Half+.06f;
            var zone=new KeeperZone{
                a=new Vector3(i==0?-x:i*x,i==0?Bar+.06f:0,GoalZ),
                b=new Vector3(i==0?x:i*x,Bar+.06f,GoalZ),radius=.06f
            };
            if(SweepZone(start,end,zone,StepTime,first,out var hit)){
                first=hit.fraction;
                result=i==0?"CROSSBAR":"POST";
            }
        }
        return first;
    }

    // Compatibility query for callers that only need an overlap test.
    bool KeeperContact(Vector3 p){
        int count=GetKeeperZones(shotZones);
        for(int i=0;i<count;i++){
            var zone=shotZones[i];
            float reach=Radius+zone.radius;
            if((p-ZoneCenter(p,zone.a,zone.b,out _)).sqrMagnitude<=reach*reach)return true;
        }
        return false;
    }

    bool ResolveKeeperContact(Vector3 previousBall,ref Vector3 position,
                              ref Vector3 velocity,ref Vector3 spin,float dt,
                              out KeeperHit hit,float until=1){
        hit=default;
        int count=GetKeeperZones(shotZones);
        bool found=false;
        for(int i=0;i<count;i++){
            if(!SweepZone(previousBall,position,shotZones[i],dt,until,out var candidate))continue;
            found=true;
            hit=candidate;
            until=hit.fraction;
        }
        if(!found)return false;
        var n=hit.normal;
        position=hit.point+n*(Radius+.0002f);
        position.y=Mathf.Max(Radius,position.y);
        var relative=velocity-hit.velocity;
        float approach=-Vector3.Dot(relative,n);
        bool glove=hit.part==KeeperPart.Glove;
        bool torso=hit.part==KeeperPart.Torso;
        if((glove||torso) && relative.magnitude<=11 && approach>.6f*relative.magnitude
            && ChestAnchor(count,out var chest) && Vector3.Distance(position,chest)<.34f){
            keeperCaught=true;
            velocity=spin=Vector3.zero;
            position=chest;
            return true;
        }
        // Impulse relative to the moving surface, with thin-shell tangential inertia.
        float restitution=glove?.32f:torso?.24f:.46f;
        float impulse=(1+restitution)*Mathf.Max(0,approach);
        var arm=-Radius*n;
        var slip=Vector3.ProjectOnPlane(relative+Vector3.Cross(spin,arm),n);
        var friction=Vector3.ClampMagnitude(-.4f*slip,(glove?.58f:.32f)*impulse);
        velocity+=n*impulse+friction;
        spin+=Vector3.Cross(arm,friction)*(1.5f/(Radius*Radius));
        return true;
    }

    bool ChestAnchor(int count,out Vector3 anchor){
        for(int i=0;i<count;i++){
            var zone=shotZones[i];
            if(zone.part!=KeeperPart.Torso)continue;
            anchor=Vector3.Lerp(zone.a,zone.b,.65f)+Vector3.back*(zone.radius+Radius);
            anchor.y=Mathf.Max(Radius,anchor.y);
            return true;
        }
        anchor=default;
        return false;
    }
}
