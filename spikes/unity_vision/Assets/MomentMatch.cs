using System;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    enum MomentPhase { Watch, Dive, Control, Result, Rise, FullTime }
    MomentPhase momentPhase;
    bool momentMatch;
    float momentTime,momentDebt,priorStrength;
    int momentSteps,momentStartClock,momentDir,momentCB,momentGK,priorAttempts,priorGoals;
    const float MomentZoomSeconds=.9f;
    string momentResult;
    Striker momentStriker;
    JToken momentDisplay,momentTail;
    float keeperPlane=GoalZ-.85f;
    Vector3 momentKeeperVelocity;

    void OpenMoment(int fixture,bool resume){
        InitCareer();
        StartMomentMatch(fixture,resume);
        // Seek by replaying real decisions. Persist one checkpoint before the first view.
        if(CommittedMomentCount==0 && tick<momentFixtureTick){
            for(int i=0;tick<momentFixtureTick && i<100;i++){
                if((bool)batch["finished"])break;
                var pick=MomentOption();
                var cmd=pick==null?new JObject{["continue"]=true}:new JObject{["pick"]=pick};
                RunPitch(cmd,false);
                ((JArray)journal["commands"]).Add(cmd);
            }
            if(tick!=momentFixtureTick)throw new InvalidOperationException("Không tìm thấy pha bóng");
            SavePitch();
            frame=Mathf.Max(0,((JArray)batch["frames"]).Count-20);
        }
        EnterMoment();
    }

    void EnterMoment(){
        priorKeeper=keeperOn;priorPoint=selectedPoint;priorLocation=location;
        priorAim=aim;priorContact=contact;priorTechnique=technique;
        priorAttempts=attempts;priorGoals=goals;priorStrength=strength;
        keeperOn=true;hasMarker=freeKick=takingRun=false;
        Release();
        SetShooting(true);
        duel=momentMatch=true;
        momentStriker=squad[1];
        attempts=goals=0;
        ball.localScale=Vector3.one*(2*Radius);
        momentPhase=MomentPhase.Watch;
        momentTime=momentDebt=momentSteps=0;
        momentScanAt=1;
        momentResult=null;
        PrepareGoalStamp();
        DisplayMatch();
        momentDir=tacticalDirection;
        Go(Page.Game);
    }

    void ExitMoment(){
        if(liveTap){
            PauseLiveTap();
            liveTap=false;
        }
        HideTactical();
        momentMatch=false;
        keeperPlane=GoalZ-.85f;
        ball.localScale=Vector3.one*(2*Radius);
        attempts=priorAttempts;goals=priorGoals;strength=priorStrength;
        momentDisplay=momentTail=null;
        goalStampTime=0;
        goalStamp.enabled=false;
        LeaveDuel();
    }

    JToken MomentOption(){
        if(!Present(batch["decision"]))return null;
        var options=batch["decision"]["options"];
        return options.FirstOrDefault(o=>o.Type==JTokenType.String && (string)o=="auto")??options[0];
    }

    void DisplayMatch(){
        var list=(JArray)batch["frames"];
        // Index -1 is the final sample of the previous batch. Interpolate
        // through the boundary instead of holding it for an entire 200 ms tick.
        int index=Mathf.FloorToInt(frame);
        ShowMomentFrame(index<0?momentTail:list[index]);
        int dir=(int)momentDisplay["clock"][0]==1?1:-1;
        var next=list[Mathf.Min(index+1,list.Count-1)];
        if((bool?)momentDisplay["goal"]==true){
            // During the goal pause the clock and source positions are frozen.
            // Ease the markers toward the actual kickoff while play is stopped.
            int first=index,kickoff=index+1;
            while(first>0 && (bool?)list[first-1]["goal"]==true)first--;
            if(first==0 && (bool?)momentTail?["goal"]==true)first--;
            while(kickoff<list.Count && (bool?)list[kickoff]["goal"]==true)kickoff++;
            if(kickoff<list.Count && (bool?)list[kickoff]["reset"]==true &&
               (int)list[kickoff]["clock"][0]==(int)momentDisplay["clock"][0]){
                float progress=Ease((frame-first)/(kickoff-first));
                ShowTactical(momentDisplay,list[kickoff],progress,dir,controlled,arrangingKickoff:true);
                return;
            }
        }
        ShowTactical(momentDisplay,next,frame-index,dir,controlled);
    }

    void WatchMoment(float dt){
        int last=((JArray)batch["frames"]).Count-1;
        frame+=5*dt;
        if(frame>=last){
            float rest=frame-last;
            frame=last;
            DisplayMatch();
            if((bool)batch["finished"]){
                if(journal!=null)SaveFinalReport();
                momentPhase=MomentPhase.FullTime;
                return;
            }
            if(momentFixture && tick==momentFixtureTick && CommittedMomentCount==0){
                var start=BeginMoment();
                if(start==null)throw new InvalidOperationException("Không thể nhận quyền điều khiển pha bóng");
                TakeMoment(start);
                return;
            }
            momentTail=momentDisplay;
            if(liveTap)AdvanceLiveTap();
            else AdvancePitch(MomentOption());
            frame=rest-1;
        }
        DisplayMatch();
    }

    void TakeMoment(JObject state){
        pendingTap=null;
        momentDir=(int)state["direction"];
        momentCB=(int)state["defender"];momentGK=(int)state["keeper"];
        momentStartClock=(int)state["clock240"];
        var actors=state["players"];
        var st=actors[controlled];var cb=actors[momentCB];var gk=actors[momentGK];
        var b=state["ball"];
        if(controlled!=(int)state["attacker"] || (int)b["owner"]!=controlled)
            throw new InvalidOperationException("Sai cầu thủ nhận bóng");
        Vector3 At(JToken p)=>TacticalWorld((float)p["x"],(float)p["y"],momentDir);
        Vector3 Motion(JToken p)=>TacticalVelocity((float)p["vx"],(float)p["vy"],momentDir);
        float Heading(JToken p)=>TacticalYaw((float)p["yaw"],momentDir);
        momentStriker=CareerStriker((string)roster[controlled],st["ratings"]);
        spot=At(b)+Vector3.up*(float)b["z"];
        selectedPoint=new Vector2(spot.x,GoalZ-spot.z);
        location=-1;
        keeperBase=At(gk).x;keeperPlane=At(gk).z;
        momentKeeperVelocity=Motion(gk);
        idleTime=0;
        Release();Ready();BeginCarry();
        carryVelocity=Motion(st);
        carryEffort=Mathf.Clamp01(carryVelocity.magnitude/SprintSpeed);
        var rotation=Quaternion.Euler(0,Heading(st),0);
        var root=At(st);
        // An owned ball and its owner share a 2D anchor. Plant the boots behind it.
        if((At(b)-root).sqrMagnitude<.09f)root=At(b)-rotation*new Vector3(.15f,0,.33f);
        root.y=RunningHipOffset(0,carryEffort);
        players[0].SetPositionAndRotation(root,rotation);
        PoseRunningLimbs(0,carryEffort,0,0,0);
        ResetTouches();
        rollVelocity=Motion(b);
        rollSpin=Vector3.Cross(Vector3.up,rollVelocity)/Radius;
        hasMarker=true;
        ResetMarker();
        centreBack=new MarkerPose{position=At(cb),velocity=Motion(cb),yaw=Heading(cb),phase=1.57f};
        observedRoll=rollVelocity;
        PoseMarker(centreBack);UpdateMarkerZones();
        FollowCarry(0);
        BeginTacticalZoom(controlled,momentCB,momentGK,momentDir);
        LoadTacticalExtras(state);
        momentPhase=MomentPhase.Dive;
        momentTime=0;
    }

    void FrameMomentBall(float dt){
        var point=cam.WorldToViewportPoint(ball.position);
        if(point.z<=0 || point.x<.16f || point.x>.84f || point.y<.08f || point.y>.9f){
            var look=Quaternion.LookRotation(ball.position-cam.transform.position);
            cam.transform.rotation=Quaternion.RotateTowards(cam.transform.rotation,look,dt*145);
        }
    }

    void TickMoment(float dt){
        goalStampTime=Mathf.Max(0,goalStampTime-dt);
        momentTime+=dt;
        switch(momentPhase){
            case MomentPhase.Watch: WatchMoment(dt);break;
            case MomentPhase.Dive:
            case MomentPhase.Rise:
                TacticalZoom(momentTime/MomentZoomSeconds);
                if(momentTime<MomentZoomSeconds)return;
                if(momentPhase==MomentPhase.Dive)momentPhase=MomentPhase.Control;
                else{momentPhase=MomentPhase.Watch;DisplayMatch();}
                momentTime=0;
                break;
            case MomentPhase.Control:
                if(momentSteps==0 && momentTime<.65f && !takingRun && carryInput==Vector2.zero)return;
                momentDebt+=dt*240;
                while(momentDebt>=1 && momentPhase==MomentPhase.Control){
                    momentDebt-=1;
                    MomentStep();
                }
                UpdateTacticalExtras(momentSteps);
                if(flying)FrameMomentBall(dt);
                break;
            case MomentPhase.Result:
                // The net can absorb the shot. A parry or block has already been
                // passed to the simulation and must stay at the contact point.
                if(momentResult=="goal" && outcome=="GOAL")AdvanceShot(dt);
                FrameMomentBall(dt);
                if(momentTime<.65f)return;
                BeginTacticalReturn();
                momentPhase=MomentPhase.Rise;
                momentTime=0;
                break;
        }
    }
}
