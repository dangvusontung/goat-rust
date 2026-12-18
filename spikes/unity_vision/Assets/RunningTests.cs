#if UNITY_EDITOR
using UnityEngine;
public partial class VisionPitch {
    void CheckSprintCuts(){
        var body=players[0];
        foreach(var direction in new[]{Vector2.left,Vector2.down}){
            ResetDuel();
            for(int frame=0;frame<45;frame++)StepCarry(Vector2.up,1f/60);
            DuelTouch(8,SprintPad,true,false);
            float peak=0;
            for(int frame=0;frame<60;frame++){
                StepCarry(Vector2.up,1f/60);
                peak=Mathf.Max(peak,sprintWeight);
            }
            if(peak<.85f || sprintWeight>.6f)throw new System.Exception("Sprint launch and settle");
            float minimumSpeed=float.MaxValue;
            for(int frame=0;frame<75;frame++){
                var previous=body.position;
                StepCarry(direction,1f/60);
                var travel=Vector3.ProjectOnPlane(body.position-previous,Vector3.up);
                minimumSpeed=Mathf.Min(minimumSpeed,travel.magnitude*60);
            }
            Debug.Log($"Sprint cut {direction} minimum speed {minimumSpeed:F2} m/s");
            if(minimumSpeed<(direction==Vector2.left?2f:.5f))throw new System.Exception("Stalled sprint cut");
        }
        ResetDuel();
    }

    void CheckCircles(){
        ResetDuel();
        var body=players[0];
        for(int lap=0;lap<4;lap++){
            bool sprint=lap%2==1;
            if(sprint)DuelTouch(8,SprintPad,true,false);
            else CancelFlick(8);
            float distance=0,minLead=float.MaxValue;
            for(int frame=0;frame<240;frame++){
                int tick=lap*240+frame;
                float angle=(tick<480?tick:960-tick)*2*Mathf.PI/240;
                var previous=body.position;
                StepCarry(new Vector2(Mathf.Sin(angle),Mathf.Cos(angle)),1f/60);
                distance+=Vector3.ProjectOnPlane(body.position-previous,Vector3.up).magnitude;
                minLead=Mathf.Min(minLead,Vector3.Dot(spot-body.position,body.forward));
            }
            Debug.Log($"CIRCLE lap {lap} speed {distance/4:F2} lead {minLead:F2}");
            if(carryResult!="" || minLead<.22f || distance/4<(sprint?5.5f:3.5f))
                throw new System.Exception("Dribble stalled or ball underfoot");
        }
        ResetDuel();
    }

    void CheckRunning(){
        CheckCircles();
        CheckSprintCuts();
        void Check(bool ok,string message){
            if(!ok)throw new System.Exception("Running "+message);
        }
        var start=spot;
        for(int i=0;i<30;i++)StepCarry(Vector2.up*.32f,1f/60);
        Check(carryVelocity.magnitude>1 && carryVelocity.magnitude<2,"walk");
        StepCarry(Vector2.up,.6f);
        Check(Mathf.Abs(carryVelocity.magnitude-4.8f)<.02f,"stick alone");
        DuelTouch(8,SprintPad,true,false);
        for(int i=0;i<60;i++)StepCarry(Vector2.up,1f/60);
        Check(carryVelocity.magnitude>6.8f && carryEffort>.95f,"sprint");
        var body=players[0];
        for(int i=0;i<8;i++){
            StepCarry(Vector2.up,.057f);
            var eye=cam.transform.position;var rotation=cam.transform.rotation;
            var focus=body.position+Vector3.up*.93f+body.forward*.28f;
            cam.transform.position=focus+body.right*3.1f;
            cam.transform.LookAt(focus);
            Capture("Build/Stride"+i+".png");
            cam.transform.SetPositionAndRotation(eye,rotation);
            Check(Vector3.Dot(ball.position-body.position,body.forward)>.38f,"ball lead");
            Check(Mathf.Abs(body.position.y)<.16f,"hip height");
        }
        StepCarry(Vector2.left,.12f);
        Check(carryLean<-.1f && carryVelocity.magnitude<6.8f,"turn");
        StepCarry(Vector2.zero,.9f);
        Check(carryVelocity.magnitude<.01f && carryEffort<.01f,"stop");
        ResetDuel();
        Check(spot==start && carryVelocity==Vector3.zero,"reset");
        for(int sample=0;sample<3;sample++){
            var stick=Vector2.up*new float[]{.15f,.33f,1f}[sample];
            if(sample==2)DuelTouch(8,SprintPad,true,false);
            float maxGap=0;
            int rollingFrames=0;
            for(int i=0;i<90;i++){
                int touches=dribbleTouches;
                var old=spot;
                float speedBefore=rollVelocity.magnitude;
                StepCarry(stick,1f/60);
                if(touches==dribbleTouches && speedBefore>.2f){
                    Check(spot!=old && rollVelocity.magnitude<speedBefore,"free roll");
                    rollingFrames++;
                }
                maxGap=Mathf.Max(maxGap,Vector3.Distance(spot,body.position));
            }
            Debug.Log($"ROLL {stick.y} {dribbleTouches} dist {Vector3.Distance(start,spot):F2} maxGap {maxGap:F2}");
            Check(rollingFrames>30 && dribbleTouches>=2 && dribbleTouches<12,"distinct touches");
            Check(sample==2?maxGap>.58f:maxGap<.55f,"lead by speed");
            StepCarry(Vector2.zero,.9f);
            Check(rollVelocity.magnitude<.01f && Vector3.Distance(spot,body.position)<.65f,"trap");
            ResetDuel();
        }
        var oldEye=cam.transform.position;var oldTurn=cam.transform.rotation;float fov=cam.fieldOfView;
        cam.transform.position=spot+new Vector3(.37f,.18f,-.47f);
        cam.transform.LookAt(spot);cam.fieldOfView=33;
        Capture("Build/BallDetail.png");
        cam.transform.SetPositionAndRotation(oldEye,oldTurn);cam.fieldOfView=fov;
        CheckPossession();
        CheckPitchLines();
        Debug.Log("RUNNING TESTS PASS");
    }
}
#endif
