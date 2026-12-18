using UnityEngine;

public partial class VisionPitch {
    Vector3 rollVelocity,rollSpin;
    readonly Vector3[] heel=new Vector3[2],toe=new Vector3[2];
    float touchDelay;
    int dribbleTouches;
    void BootEnds(int foot,out Vector3 back,out Vector3 front){
        var shin=jointsOutfield[0,foot];
        back=shin.TransformPoint(0,-.435f,-.025f);
        front=shin.TransformPoint(0,-.435f,.158f);
    }
    void ResetTouches(){
        rollVelocity=rollSpin=Vector3.zero;
        carryResult="";
        dribbleTouches=0;touchDelay=0;
        for(int i=0;i<2;i++)BootEnds(i,out heel[i],out toe[i]);
    }

    // Move the player towards the next touch. Only a boot impact changes
    // the ball's horizontal momentum between turf steps.
    void DribbleTick(Vector2 input,float pace,float targetSpeed,bool collecting,Vector3 desiredDirection){
        const float dt=StepTime;
        var body=players[0];
        var dir=body.forward;
        var root=body.position;root.y=0;
        var gap=spot-Vector3.up*Radius-root;
        float lead=collecting?.29f:.28f+(.23f+Current.leadOffset)*carryEffort;
        var error=gap-dir*lead;
        var chase=Vector3.ClampMagnitude(error*(collecting?Current.recovery:4),3.5f);
        if(input.sqrMagnitude<.001f && !collecting)chase=-carryVelocity+Vector3.ClampMagnitude(error*8,pace);
        var movement=Vector3.ClampMagnitude(carryVelocity+chase,SprintSpeed+1);
        // Brake relative to the ball before a cut can carry the player past it.
        // Intercept from behind even when the ball has stopped between steps.
        float behind=Vector3.Dot(gap,dir);
        float missed=1-Mathf.SmoothStep(0,1,Mathf.InverseLerp(.06f,.26f,behind));
        float distant=Mathf.InverseLerp(.70f,.89f,gap.magnitude);
        float assist=Mathf.Max(missed,distant);
        if(assist>0){
            var intercept=rollVelocity+(gap-dir*.25f)*Current.recovery;
            movement=Vector3.Lerp(movement,Vector3.ClampMagnitude(intercept,SprintSpeed+1),assist);
        }
        // Keep a boot-length of space while following a rolling ball around a bend.
        if(!collecting && input.sqrMagnitude>.001f && dribbleTouches>0){
            float closing=Vector3.Dot(movement-rollVelocity,dir);
            float allowance=(behind-(.33f+Current.leadOffset))*12;
            movement-=dir*Mathf.Max(0,closing-allowance);
            var side=body.right;
            float lateral=Vector3.Dot(rollVelocity-movement,side)+12*Vector3.Dot(gap,side);
            movement=Vector3.ClampMagnitude(movement+side*lateral,SprintSpeed+1);
        }
        // Count travelled steps so the launch ends on the same gait at any frame rate.
        bool sprint=SprintHeld && input.sqrMagnitude>.001f;
        if(!sprint){
            sprintSteps=0;
            pushPending=false;
        }else if(sprintSteps==0 && pace<6){
            pushPending=true;
        }
        float stride=.53f+pace*.154f;
        // Keep stepping around a trapped ball while the intercept limits translation.
        float footSpeed=Mathf.Max(movement.magnitude,Mathf.Min(3,pace)*assist);
        float stepCount=dt*footSpeed/stride;
        if(sprint)sprintSteps=Mathf.Min(2,sprintSteps+stepCount);
        float launch=Ease(sprintSteps/.36f)*(1-Ease(sprintSteps-1));
        float intensity=sprint && !collecting && dribbleTouches>0?Mathf.Max(launch,Mathf.InverseLerp(4.8f,SprintSpeed,pace)*.54f):0;
        sprintWeight=Mathf.MoveTowards(sprintWeight,intensity,dt*10);
        carryPhase=Mathf.Repeat(carryPhase+Mathf.PI*stepCount,2*Mathf.PI);
        root+=movement*dt;
        root.y=RunningHipOffset(carryPhase,carryEffort,sprintWeight);
        body.position=root;
        PoseRunningLimbs(carryPhase,carryEffort,carryLean,carryAcceleration,sprintWeight);

        var next=spot;
        StepBall(ref next,ref rollVelocity,ref rollSpin);
        touchDelay-=dt;
        var first=new KeeperHit{fraction=1};
        bool hit=false;
        for(int i=0;i<2;i++){
            BootEnds(i,out var a,out var b);
            var shoe=new KeeperZone{a=a,b=b,radius=.066f,velocityA=(a-heel[i])/dt,velocityB=(b-toe[i])/dt};
            heel[i]=a;toe[i]=b;
            if((input.sqrMagnitude>0 || rollVelocity.sqrMagnitude>0) && touchDelay<=0 && SweepZone(spot,next,shoe,dt,first.fraction,out var contactHit)){
                hit=true;first=contactHit;
            }
        }
        if(hit){
            float closing=Mathf.Max(0,Vector3.Dot(first.velocity-rollVelocity,first.normal));
            float stepTime=Mathf.Min(.5f,stride/Mathf.Max(1,pace));
            float desired=Mathf.MoveTowards(pace,targetSpeed,stepTime*4);
            float boost=Mathf.Clamp(closing*.42f,.18f+.96f*carryEffort,.4f+1.1f*carryEffort);
            float bend=Ease(Mathf.Abs(carryLean)/.16f);
            float exit=input.sqrMagnitude<.001f?0:desired+boost-Mathf.Min(.68f,boost*.85f)*bend;
            // Guide the ball through a cut until the hips have caught up.
            float turnAngle=Vector3.Angle(dir,desiredDirection);
            bool cutting=input.sqrMagnitude>.001f && (collecting || turnAngle>25);
            if(cutting)exit=Mathf.Min(exit,Mathf.Lerp(4.6f,3.5f,Ease((turnAngle-45)/110)));
            if(pushPending && !cutting && sprintSteps<2)exit+=.65f;
            pushPending=false;
            var normal=Vector3.ProjectOnPlane(first.normal,Vector3.up);
            var intent=cutting?desiredDirection.normalized:Quaternion.AngleAxis(carryLean*42,Vector3.up)*dir;
            var kickDir=(intent+.11f*normal).normalized;
            rollVelocity=kickDir*exit;
            rollSpin=Vector3.Cross(Vector3.up,rollVelocity)*(.65f/Radius);
            next=Vector3.Lerp(spot,next,first.fraction)+rollVelocity*(dt*(1-first.fraction));
            touchDelay=Mathf.Clamp(stride/Mathf.Max(pace,1)*.60f,.12f,.29f);
            dribbleTouches++;
        }
        next.y=Radius;
        CheckCarryLines(ref next);
        if(next!=spot){
            location=-1;
            selectedPoint=new Vector2(next.x,GoalZ-next.z);
            ball.Rotate(rollSpin,rollSpin.magnitude*Mathf.Rad2Deg*dt,Space.World);
            ball.position=spot=next;
        }
    }
}
