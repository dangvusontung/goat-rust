using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    void TrackMomentKeeper(float dt){
        float depth=GoalZ-keeperPlane;
        float lane=Mathf.Clamp(depth*spot.x/Mathf.Max(.85f,GoalZ-spot.z),-2.85f,2.85f);
        var target=new Vector3(lane-keeperBase,0,depth-.85f);
        momentKeeperVelocity=Vector3.MoveTowards(momentKeeperVelocity,Vector3.ClampMagnitude(target*3,3.7f),12*dt);
        keeperBase+=momentKeeperVelocity.x*dt;
        keeperPlane+=momentKeeperVelocity.z*dt;
    }

    int momentScanAt;

    // Six 200 ms relative line segments. Test the intervening path, not just
    // samples. Only give up the ball for imminent contact, or before a shot.
    static bool InMomentPath(Vector3 a,Vector3 b,float clearance){
        a.y=b.y=0;
        var line=b-a;
        float t=Mathf.Clamp01(-Vector3.Dot(a,line)/Mathf.Max(1e-6f,line.sqrMagnitude));
        return (a+t*line).sqrMagnitude<clearance*clearance;
    }

    bool InterceptAhead(bool shot){
        var origin=ball.position;
        var roll=rollVelocity;
        if(shot){
            var aimVector=new Vector3(aim.x-origin.x,0,GoalZ-origin.z);
            roll=aimVector.normalized*Mathf.Lerp(8,TopSpeed(technique),strength);
        }
        momentScanAt=momentSteps+24;
        for(int slot=0;slot<22;slot++){
            if(tacticalTracks[slot]==null)continue;
            var start=TacticalExtraPosition(slot,momentSteps);
            for(int i=1;i<=6;i++){
                var end=TacticalExtraPosition(slot,momentSteps+48*i);
                float t=i*.2f;
                var prev=start-origin-roll*(t-.2f);
                var next=end-origin-roll*t;
                var bodyA=start-players[0].position-carryVelocity*(t-.2f);
                var bodyB=end-players[0].position-carryVelocity*t;
                if(shot){
                    if(InMomentPath(prev,next,.78f))return true;
                }else{
                    if(i==1 && (InMomentPath(prev,next,.78f) || InMomentPath(bodyA,bodyB,.7f)))return true;
                    if(InMomentPath(prev,next,2.5f) || InMomentPath(bodyA,bodyB,2.5f))
                        momentScanAt=momentSteps+6;
                }
                start=end;
                if(shot && origin.z+roll.z*t>GoalZ)break;
            }
        }
        return false;
    }

    void MomentStep(){
        if(momentSteps>0 && !flying && takingRun && runElapsed+StepTime>=plantDuration && InterceptAhead(true)){
            FinishMoment((spot-players[0].position).sqrMagnitude<3.9f?"shoot":"loose",false);
            return;
        }
        momentSteps++;
        if(takingRun)RunUpStep(StepTime);
        else if(flying)AdvanceShot(StepTime);
        else StepCarry(carryInput,StepTime);

        if(outcome!=""){
            string result=outcome switch {
                "GOAL"=>"goal","WIDE"=>"out","OVER"=>"out","BLOCK"=>"tackle",
                "SAVED" when (hips-ball.position).sqrMagnitude<12=>"keeper",
                _=>"loose"
            };
            FinishMoment(result,true);
        }else if(carryResult!=""){
            string result=carryResult switch {
                "VÀO!"=>"goal","MẤT BÓNG"=>"tackle","THỦ MÔN CẢN PHÁ"=>"keeper",
                "RA NGOÀI"=>"out",_=>"loose"
            };
            FinishMoment(result,false);
        }else if(flying){
            if(momentSteps>=2400)FinishMoment("loose",true);
        }else if(momentSteps>=1440 || (momentSteps>=momentScanAt && InterceptAhead(false))){
            bool controlledBall=(ball.position-players[0].position).sqrMagnitude<1.5f;
            FinishMoment(controlledBall?(takingRun?"shoot":"carry"):"loose",false);
        }
    }

    void FinishMoment(string result,bool shot){
        // Rust checks the ball after conversion to pitch coordinates. Use its
        // 10-micrometre tolerance for a parry just over the line as well.
        if(Mathf.Abs(ball.position.x)>=PitchSide+Radius-.00001f)result="out";
        else if(ball.position.z>=GoalZ+Radius-.00001f)
            result=Mathf.Abs(ball.position.x)+Radius<Half && ball.position.y+Radius<Bar?"goal":"out";
        int last=result=="tackle"?momentCB:result=="keeper" || (shot && keeperHitTime>=0)?momentGK:controlled;
        JObject Pose(int slot,Vector3 p,Vector3 v){
            var xy=TacticalPitch(p,momentDir);
            return new JObject{["slot"]=slot,["x"]=xy.x,["y"]=xy.y,["vx"]=v.z*momentDir,["vy"]=v.x*momentDir};
        }
        var velocity=shot?speed:rollVelocity;
        var end=Pose(last,ball.position,velocity);
        end.Remove("slot");
        end["z"]=ball.position.y;end["vz"]=velocity.y;end["lastTouch"]=last;
        var playersAtEnd=new JArray(
            Pose(controlled,players[0].position,shot?Vector3.zero:carryVelocity),
            Pose(momentCB,centreBack.position,centreBack.velocity),
            Pose(momentGK,hips,shot?Vector3.zero:momentKeeperVelocity));
        var payload=new JObject{["steps"]=momentSteps,["outcome"]=result,["shot"]=shot,
            ["players"]=playersAtEnd,["ball"]=end};
        var ack=ResolveMoment(payload);
        ShowMomentFrame(ack["frames"][0]);
        momentResult=result;
        Release();takingRun=false;flying=false;
        momentPhase=MomentPhase.Result;
        momentTime=0;
        Debug.Log($"GOAT moment {momentDir} {result} steps={momentSteps} end={tick} clock={ack["clock240"]} digest={ack["digest"]}");
    }
}
