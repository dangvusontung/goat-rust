using UnityEngine;

public partial class VisionPitch
{
    float SprintSpeed=>Current.sprintSpeed;
    Vector3 carryVelocity,carryEye;
    float carryPhase,carryEffort,carryLean,carryAcceleration,carryRemainder;

    float sprintSteps,sprintWeight;
    bool pushPending;

    void BeginCarry(){
        sprintSteps=sprintWeight=0;
        pushPending=false;
        strikeMomentum=Vector3.zero;
        carryVelocity=Vector3.zero;
        carryPhase=carryEffort=carryLean=carryAcceleration=carryRemainder=0;
        carryEye=spot;
        aim=new Vector2(0,Bar*.5f);
        PoseStriker(-1);
        ResetTouches();
        FollowCarry(0);
    }

    void StepCarry(Vector2 input,float dt){
        aim=new Vector2(0,Bar*.5f);
        input=Vector2.ClampMagnitude(input,1);
        float stick=input.magnitude;
        float targetSpeed=SprintHeld && stick>0?SprintSpeed:4.8f*stick;
        var body=players[0];
        carryRemainder+=dt;
        while(carryRemainder>=StepTime){
            const float step=StepTime;
            carryRemainder-=step;
            var forward=Vector3.ProjectOnPlane(cam.transform.forward,Vector3.up).normalized;
            var desired=forward*input.y+Vector3.Cross(Vector3.up,forward)*input.x;
            float before=carryVelocity.magnitude;
            float effort=before/SprintSpeed;
            // Brake before cutting back. On release coast straight to a stop.
            var toBall=Vector3.ProjectOnPlane(spot-body.position,Vector3.up);
            bool loose=toBall.sqrMagnitude>.81f*.81f;
            bool collecting=loose || (rollVelocity.sqrMagnitude>.04f && (stick<.001f || Vector3.Angle(desired,rollVelocity)>55));
            var facing=stick>.001f?desired:before>.1f?body.forward:new Vector3(-spot.x,0,Mathf.Max(.1f,GoalZ-spot.z));
            bool pursue=loose || (collecting && stick<.001f);
            if(pursue)facing=toBall+rollVelocity*.12f;
            float angle=Vector3.SignedAngle(body.forward,facing,Vector3.up);
            float turnRate=Mathf.Lerp(540,300,effort)*Current.turnScale;
            float cut=Ease((Mathf.Abs(angle)-20)/90);
            float turn=Mathf.Clamp(angle,-turnRate*step,turnRate*step);
            body.rotation=Quaternion.AngleAxis(turn,Vector3.up)*body.rotation;
            float target=targetSpeed*(1-Current.cutLoss*cut);
            if(pursue)target=Mathf.Min(SprintSpeed+.65f,rollVelocity.magnitude+1.25f);
            float pace=Mathf.MoveTowards(before,target,step*(target<before?15:(13-5*effort)*Current.accelerationScale));
            carryVelocity=body.forward*pace;
            pace=carryVelocity.magnitude;
            float blend=1-Mathf.Exp(-12*step);
            carryEffort=Mathf.Lerp(carryEffort,pace/SprintSpeed,blend);
            carryLean=Mathf.Lerp(carryLean,turn/(turnRate*step)*carryEffort,blend);
            carryAcceleration=Mathf.Lerp(carryAcceleration,Mathf.Clamp((pace-before)/(13*step),-1,1),blend);

            DribbleTick(input,pace,targetSpeed,collecting,desired);
            if(carryResult!="")break;
            FollowCarry(step);
            if(momentMatch)TrackMomentKeeper(step);
            else keeperBase=Mathf.MoveTowards(keeperBase,Mathf.Clamp(.85f*spot.x/Mathf.Max(.85f,GoalZ-spot.z),-2.85f,2.85f),step*3.7f);
            RestKeeper(step);
        }
    }

    void FollowCarry(float dt){
        carryEye=Vector3.Lerp(carryEye,spot,1-Mathf.Exp(-8*dt));
        var toGoal=new Vector3(-carryEye.x,0,Mathf.Max(1.5f,GoalZ-carryEye.z));
        var facing=Quaternion.LookRotation(toGoal);
        float close=1-Mathf.InverseLerp(4,12,toGoal.magnitude);
        float shoulder=1.05f-.45f*close;
        var eye=carryEye-Vector3.up*Radius+facing*new Vector3(shoulder,2.2f+.65f*close,-5.4f);
        float yaw=-Mathf.Atan2(shoulder,toGoal.magnitude+5.4f)*Mathf.Rad2Deg;
        cam.fieldOfView=45+close*8+3*Ease((carryEffort-.67f)/.33f);
        cam.transform.SetPositionAndRotation(eye,facing*Quaternion.Euler(7+close*6,yaw,0));
    }
}
