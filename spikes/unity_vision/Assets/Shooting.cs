using UnityEngine;

public partial class VisionPitch
{
    const float GoalZ=13, Half=3.66f, Bar=2.44f, DrillRadius=.12f, StepTime=1f/240;
    float Radius=>momentMatch?.11f:DrillRadius;
    Vector3 spot=new Vector3(0,DrillRadius,1);
    Transform goal,keeper,farGoal;
    bool shooting,keeperOn=true,flying;
    int technique,goals,attempts;
    Vector2 contact,aim=new Vector2(2.3f,1.35f);
    float strength=.72f,clock,carry,launchSpeed,diveX,diveHeight;
    Vector3 speed,omega; // m/s and rad/s in pitch coordinates
    float AeroScale=>.5f*1.2f*Mathf.PI*Radius*Radius/.43f;
    Vector3 AirAcceleration(Vector3 velocity,Vector3 spin){
        float v=velocity.magnitude;
        if(v<.01f)return Vector3.zero;
        var cross=Vector3.Cross(spin,velocity);
        float ratio=Radius*cross.magnitude/(v*v);
        // Simplified fit near Asai et al. (2007), Sp=.18, Cs and Cd about .25.
        float cs=.5f*ratio/(.18f+ratio);
        // Smooth drag transition, tuned for this drill's ball.
        float slow=1-Mathf.SmoothStep(0,1,Mathf.InverseLerp(10,18,v));
        float cd=.18f+.24f*slow+.39f*Mathf.Min(.3f,ratio);
        return AeroScale*v*(cs*v*cross.normalized-cd*velocity);
    }
    void StepBall(ref Vector3 p,ref Vector3 v,ref Vector3 spin){
        const float dt=StepTime;
        if(p.y<=Radius && v.y==0){
            // Continuous support. Resolve sliding before applying rolling losses.
            if(Grip(ref v,ref spin,9.81f*dt)){
                v=Vector3.MoveTowards(v,Vector3.zero,(1.9f+.013f*v.sqrMagnitude)*dt);
                spin=Vector3.Cross(Vector3.up,v)/Radius+Vector3.up*spin.y;
            }
            spin.y*=Mathf.Exp(-2*dt);
            p+=v*dt;
            return;
        }
        var acceleration=AirAcceleration(v,spin)+Vector3.down*9.81f;
        p+=(v+.5f*dt*acceleration)*dt;
        v+=acceleration*dt;
        spin*=Mathf.Exp(-.12f*dt);
        if(p.y>Radius || v.y>=0)return;
        p.y=Radius;
        float incoming=-v.y;
        v.y=incoming>.8f?.54f*incoming:0;
        Grip(ref v,ref spin,incoming+v.y);
    }

    bool Grip(ref Vector3 v,ref Vector3 spin,float normalDelta){
        // Contact velocity v + omega x (-R up). For a thin shell the
        // tangential effective inverse mass is (1 + 3/2)/m.
        var slip=v+Vector3.Cross(spin,Vector3.down*Radius);
        slip.y=0;
        var stop=-.4f*slip;
        float limit=.42f*normalDelta;
        var delta=Vector3.ClampMagnitude(stop,limit);
        v+=delta;
        spin+=Vector3.Cross(Vector3.down,delta)*(1.5f/Radius);
        return stop.sqrMagnitude<=limit*limit;
    }
    readonly Vector3[] path=new Vector3[96];
    int pathCount,frames;
    string outcome="";
    void MakeGoal(){
        goal=Group("Shooting practice",transform,new Vector3(0,0,GoalZ));

        foreach(int side in new[]{-1,1}){
            float x=side*(Half+.06f);
            Shape(goal,new Vector3(x,Bar/2,0),new Vector3(.12f,Bar,.12f),White);
            Shape(goal,new Vector3(x,Bar/2,1.7f),new Vector3(.05f,Bar,.05f),White);
        }
        Shape(goal,new Vector3(0,Bar+.06f,0),new Vector3(2*Half+.24f,.12f,.12f),White);
        TrainingPitch();
        MakeNet();
        var far=farGoal=Group("Opposite goal",goal,Vector3.back*PitchLength);
        far.localRotation=Quaternion.Euler(0,180,0);
        for(int i=0;i<5;i++)Instantiate(goal.GetChild(i),far,false);
        var farNet=Instantiate(netRenderer,far,false);
        farNet.GetComponent<MeshFilter>().sharedMesh=Instantiate(netMesh);
        MakeKeeper();
        Athlete(0);
    }
    void SetShooting(bool enabledMode){
        if(!goal)MakeGoal();
        shooting=enabledMode;
        players[0].gameObject.SetActive(shooting);
        smallPitch.gameObject.SetActive(!shooting);
        goal.gameObject.SetActive(shooting);
        for(int i=1;i<6;i++)players[i].gameObject.SetActive(!shooting);
        keeper.gameObject.SetActive(shooting && keeperOn);
        ResetDrill();
        if(!shooting){cam.fieldOfView=78;DrawWorld(0);return;}
        PlacePoint(selectedPoint,location);
    }
    void Ready(){
        highlightStatus=0;
#if UNITY_ANDROID && !UNITY_EDITOR
        videoLabel="LƯU MP4";
        exportView=-1;
#endif
        clip.Clear();
        flying=false;outcome="";carry=clock=diveX=diveHeight=0;
        shotFinger=-1;pathCount=frames=0;
        ball.SetPositionAndRotation(spot,Quaternion.identity);
        recovery=0;
        ResetNet();
        keeperHitTime=-1;
        keeperHitPoint=Vector3.zero;
        keeperCaught=false;
        ResetKeeperAI();
        PoseStriker(-1);
    }
    // Laces, inside, outside, toe and backheel.
    static readonly float[] MaxSpeed={34,27,30,31,19};
    static readonly float[] Loft={.105f,.105f,.105f,.06f,.04f};
    static readonly float[] SpinResponse={1,1,1,.38f,.55f};
    void Shoot(){
        if(flying)return;
        var rollingPose=ball.rotation;
        Ready();
        if(duel)ball.rotation=rollingPose;
        attempts++;
        flying=true;
        // Calibrated for a right foot. Contact is expressed in rear-view ball radii, Y up.
        launchSpeed=Mathf.Lerp(8,TopSpeed(technique),strength);
        float depth=GoalZ-spot.z;
        float range=new Vector2(aim.x-spot.x,depth).magnitude;
        float pitch=Mathf.Atan2(aim.y-Radius,range)+Loft[technique]-contact.y*(technique==4?.19f:.40f);
        // Effective moment arm of the foot impulse, not a literal shoe mesh.
        // A thin spherical shell has I = 2/3 m r². Offset × impulse gives spin.
        float sweep=technique==2?1:technique==1?-1:0;
        float lateral=.12f*contact.x*SpinResponse[technique]-.126f*sweep*Bend(technique);
        float azimuth=Mathf.Atan2(aim.x-spot.x,depth)+.08f*lateral/(.10f+Mathf.Abs(lateral));
        var error=new System.Random(attempts*7919);
        float spread=Spread(range);
        azimuth+=(float)(2*error.NextDouble()-1)*spread;
        pitch+=(float)(2*error.NextDouble()-1)*spread*.65f;
        var launch=Quaternion.Euler(-pitch*Mathf.Rad2Deg,azimuth*Mathf.Rad2Deg,0);
        speed=launch*Vector3.forward*launchSpeed;
        var lever=launch*new Vector3(lateral,.11f*contact.y*SpinResponse[technique],0)*Radius;
        omega=Vector3.Cross(lever,speed)*(1.5f/(Radius*Radius));
        RecordShot();
    }
    void AdvanceShot(float dt){
        if(replaying){PlayClip(dt);return;}
        PoseStriker(flying||outcome!=""?clock:-1,bootFinger>=0);
        if(!flying){
            RestKeeper(dt);AfterShot(dt);
            if(freeKick)PoseWall(clock);
            if(outcome!="" && recovery>0 && clip.Count>0 && clip[clip.Count-1].time<arrival+.65f)RecordShot();
            return;
        }
        carry+=dt;
        while(carry>=StepTime && flying){carry-=StepTime;FlightStep();RecordShot();}
    }
    void FlightStep(){
        const float dt=StepTime;
        clock+=dt;
        var start=ball.position;
        var p=start;
        if(keeperOn)UpdateKeeperAI(start,speed,dt);
        StepBall(ref p,ref speed,ref omega);
        if(hasMarker && MarkerContact(start,ref p,true)){
            ball.position=p;FinishShot("BLOCK");return;
        }
        if(freeKick){
            PoseWall(clock);
            if(BlockWall(start,ref p,ref speed,ref omega,dt)){
                ball.position=p;FinishShot("WALL");return;
            }
        }
        float until=FrameContact(start,p,out string result);
        // The entire ball must cross before a goal can be awarded.
        if(p.z>=GoalZ+Radius && p.z>start.z){
            float crossing=Mathf.Clamp01((GoalZ+Radius-start.z)/(p.z-start.z));
            if(crossing<until || result==null){
                until=crossing;
                var atLine=Vector3.Lerp(start,p,crossing);
                result=Mathf.Abs(atLine.x)+Radius>=Half?"WIDE":atLine.y+Radius>=Bar?"OVER":"GOAL";
            }
        }
        if(keeperOn && ResolveKeeperContact(start,ref p,ref speed,ref omega,dt,out var hit,until)){
            if(keeperHitTime<0){
                keeperHitTime=clock-dt*(1-hit.fraction);
                keeperHitPoint=hit.point;
            }
            // Resume from impact on the next tick so a deflection can still score.
            result=keeperCaught||speed.z<=0?"SAVED":null;
        }else if(result!=null){
            p=Vector3.Lerp(start,p,until);
        }
        ball.position=p;
        if(momentMatch && Mathf.Abs(p.x)>=PitchSide+Radius)result="WIDE";
        if(++frames%6==0 && pathCount<path.Length)path[pathCount++]=p;
        ball.Rotate(omega,omega.magnitude*Mathf.Rad2Deg*dt,Space.World);
        bool touched=keeperHitTime>=0;
        if(result=="GOAL")goals++;
        else if(touched && (result=="WIDE" || result=="OVER"))result="SAVED";
        if(result==null && (clock>=4 || speed.z<(touched?.001f:.15f)))
            result=touched?"SAVED":"SHORT";
        if(result!=null)FinishShot(result);
    }
    void FinishShot(string result){
        outcome=result;flying=false;recovery=0;
        BeginRebound(result);
        arrival=clock;
        Debug.Log($"Shot {result} ({technique}) {launchSpeed:F1} m/s");
    }
}
