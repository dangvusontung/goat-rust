using UnityEngine;

public partial class VisionPitch {
    [System.Serializable]
    struct MarkerPose {
        public Vector3 position,velocity;
        public float yaw,phase,reach;
        public static MarkerPose Blend(MarkerPose a,MarkerPose b,float t)=>new MarkerPose{
            position=Vector3.Lerp(a.position,b.position,t),
            velocity=Vector3.Lerp(a.velocity,b.velocity,t),
            yaw=Mathf.LerpAngle(a.yaw,b.yaw,t),
            phase=Mathf.Lerp(a.phase,b.phase,t),
            reach=Mathf.Lerp(a.reach,b.reach,t)
        };
    }

    bool hasMarker;
    Transform[] markerBones;
    MarkerPose centreBack;
    Vector3 observedRoll,committedStep;
    float challengeTime;
    readonly KeeperZone[] markerZones=new KeeperZone[8];

    void ResetMarker(){
        if(!hasMarker){
            if(markerBones!=null)markerBones[0].gameObject.SetActive(false);
            return;
        }
        if(markerBones==null){
            var opponent=Instantiate(players[0],goal);
            opponent.name="Centre back";
            var skin=opponent.GetComponent<SkinnedMeshRenderer>();
            skin.sharedMesh=OppositionKit();
            markerBones=skin.bones;
        }
        markerBones[0].gameObject.SetActive(true);
        var ballGround=spot-Vector3.up*Radius;
        var lane=(Vector3.forward*GoalZ-ballGround).normalized;
        centreBack=new MarkerPose{position=ballGround+lane*6,yaw=Quaternion.LookRotation(-lane).eulerAngles.y};
        challengeTime=0;
        observedRoll=committedStep=Vector3.zero;
        PoseMarker(centreBack);
        UpdateMarkerZones();
    }

    void MoveMarker(Vector3 ballGround,bool shot){
        const float dt=StepTime;
        if(!momentMatch && !shot && dribbleTouches==0 && !takingRun)return;
        var toBall=ballGround-centreBack.position;
        var lane=(Vector3.forward*GoalZ-ballGround).normalized;
        var facing=Quaternion.Euler(0,centreBack.yaw,0)*Vector3.forward;
        float distance=toBall.magnitude;
        bool beaten=Vector3.Dot(toBall,lane)>.25f;
        // React to visible roll, never to the next joystick direction.
        observedRoll=Vector3.Lerp(observedRoll,rollVelocity,1-Mathf.Exp(-dt/.13f));
        var target=ballGround+observedRoll*.26f;
        if(!beaten){
            target+=lane*1.45f;
            target.x-=Mathf.Clamp(ballGround.x/6,-1,1)*.32f;
        }
        var wanted=Vector3.ClampMagnitude((target-centreBack.position)*4,beaten?6.35f:3.35f);
        if(shot)wanted=Vector3.zero;
        challengeTime=Mathf.Max(0,challengeTime-dt);
        if(!shot && challengeTime==0 && distance<1.48f && Vector3.Dot(facing,toBall)>.65f*distance){
            challengeTime=.72f;
            committedStep=(toBall+observedRoll*.075f).normalized;
        }
        // A planted foot commits the tackle. Recovery limits acceleration after a miss.
        bool lunging=challengeTime>.44f;
        if(lunging)wanted=committedStep*3.8f;
        float acceleration=lunging?24:challengeTime>0?6.5f:12;
        centreBack.velocity=Vector3.MoveTowards(centreBack.velocity,wanted,acceleration*dt);
        var look=lunging?committedStep:beaten?target-centreBack.position:toBall;
        float yaw=Mathf.Atan2(look.x,look.z)*Mathf.Rad2Deg;
        centreBack.yaw=Mathf.MoveTowardsAngle(centreBack.yaw,yaw,(challengeTime>0?165:350)*dt);
        centreBack.position+=centreBack.velocity*dt;
        var separation=centreBack.position-players[0].position;
        separation.y=0;
        if(separation.sqrMagnitude<.49f*.49f)
            centreBack.position+=separation.normalized*(.49f-separation.magnitude);
        centreBack.phase+=centreBack.velocity.magnitude*dt*Mathf.PI/(.5f+.15f*centreBack.velocity.magnitude);
        float extension=Ease((.72f-challengeTime)/.14f)*Ease((challengeTime-.24f)/.23f);
        centreBack.reach=extension*(Vector3.Cross(facing,committedStep).y<0?-1:1);
        PoseMarker(centreBack);
    }

    void PoseMarker(MarkerPose pose){
        var bones=markerBones;
        var rotation=Quaternion.Euler(0,pose.yaw,0);
        var local=Quaternion.Inverse(rotation)*pose.velocity;
        float shuffle=Mathf.Clamp(local.x/4,-1,1);
        float run=Ease((local.z-1)/4);
        float reach=Mathf.Abs(pose.reach);
        float step=Mathf.Cos(pose.phase);
        float motion=Mathf.Clamp01(local.magnitude/2);
        float height=Mathf.Lerp(-.077f,-.025f,run)-reach*.075f;
        bones[1].localRotation=Quaternion.Euler(13+reach*13,pose.reach*19,-shuffle*13);
        for(int i=0;i<2;i++){
            float side=i*2-1;
            float lift=Mathf.Max(0,side*Mathf.Sin(pose.phase))*motion;
            var guard=new Vector2(-24+side*step*local.z*4,42+lift*24);
            var leg=Vector2.Lerp(guard,GaitSample(runKeys,pose.phase+i*Mathf.PI),run);
            float spread=side*(15-10*run)+shuffle*side*step*12;
            bool poke=pose.reach*side>0;
            leg=Vector2.Lerp(leg,poke?new Vector2(-40,12):new Vector2(-7,50),reach);
            spread=Mathf.Lerp(spread,side*(poke?3:18),reach);
            height=Mathf.Max(height,SoleOffset(leg)-.93f*(1-Mathf.Cos(spread*Mathf.Deg2Rad)));
            bones[2+i*2].localRotation=Quaternion.Euler(leg.x,0,spread);
            bones[3+i*2].localRotation=Quaternion.Euler(leg.y,0,0);
            bones[6+i*2].localRotation=Quaternion.Euler(12-side*step*motion*(12+25*run),0,side*(38-20*run+reach*14));
            bones[7+i*2].localRotation=Quaternion.Euler(-39-27*run,0,-side*12);
        }
        bones[0].SetPositionAndRotation(pose.position+Vector3.up*height,rotation);
    }

    void UpdateMarkerZones(){
        void Zone(int index,Vector3 a,Vector3 b,float radius){
            ref var zone=ref markerZones[index];
            zone.velocityA=(a-zone.a)/StepTime;
            zone.velocityB=(b-zone.b)/StepTime;
            zone.a=a;zone.b=b;zone.radius=radius;
        }
        for(int i=0;i<2;i++){
            var knee=markerBones[3+i*2];
            var ankle=knee.TransformPoint(0,-.435f,-.025f);
            Zone(i,ankle,knee.TransformPoint(0,-.435f,.158f),.075f);
            Zone(i+2,knee.position,ankle,.082f);
            Zone(i+4,markerBones[2+i*2].position,knee.position,.1f);
        }
        var spine=markerBones[1];
        Zone(6,spine.position,spine.TransformPoint(0,.48f,0),.205f);
        var head=spine.TransformPoint(0,.745f,0);
        Zone(7,head,head,.14f);
    }

    bool MarkerContact(Vector3 start,ref Vector3 end,bool shot){
        MoveMarker(new Vector3(start.x,0,start.z),shot);
        UpdateMarkerZones();
        if((start-centreBack.position).sqrMagnitude>5)return false;
        float first=1;
        bool blocked=false;
        foreach(var zone in markerZones){
            if(!SweepZone(start,end,zone,StepTime,first,out var hit))continue;
            first=hit.fraction;
            blocked=true;
        }
        if(blocked)end=Vector3.Lerp(start,end,first);
        return blocked;
    }
}
