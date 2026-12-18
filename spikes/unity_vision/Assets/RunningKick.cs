using UnityEngine;

public partial class VisionPitch {
    Vector3 approachStart;
    Quaternion approachFacing;
    readonly Quaternion[] approachJoints=new Quaternion[9];
    float plantDuration,kickRollTime;
    Vector3 strikeMomentum;

    void RememberStride(){
        approachJoints[0]=chest.localRotation;
        for(int i=0;i<4;i++){
            approachJoints[1+i]=limbs[0,i].localRotation;
            approachJoints[5+i]=jointsOutfield[0,i].localRotation;
        }
    }
    void BlendStride(float weight){
        chest.localRotation=Quaternion.Slerp(approachJoints[0],chest.localRotation,weight);
        for(int i=0;i<4;i++){
            limbs[0,i].localRotation=Quaternion.Slerp(approachJoints[1+i],limbs[0,i].localRotation,weight);
            jointsOutfield[0,i].localRotation=Quaternion.Slerp(approachJoints[5+i],jointsOutfield[0,i].localRotation,weight);
        }
    }
    void StartRunningKick(){
        takingRun=true;runElapsed=0;
        approachStart=players[0].position;
        approachFacing=players[0].rotation;
        RememberStride();
        var target=Quaternion.LookRotation(new Vector3(aim.x-spot.x,0,Mathf.Max(.01f,GoalZ-spot.z)));
        strikeMomentum=Vector3.ClampMagnitude(carryVelocity,SprintSpeed);
        kickRollTime=0;
        plantDuration=Mathf.Lerp(.125f,.093f,carryEffort)+.09f*Quaternion.Angle(approachFacing,target)/180;
    }
    void PlantForKick(float t){
        // Keep the live roll through the final step. The replay starts at contact.
        while(kickRollTime+StepTime<=t*plantDuration){
            var next=spot;
            StepBall(ref next,ref rollVelocity,ref rollSpin);
            CheckCarryLines(ref next);
            ball.position=spot=next;
            if(carryResult!=""){takingRun=false;return;}
            ball.Rotate(rollSpin,rollSpin.magnitude*Mathf.Rad2Deg*StepTime,Space.World);
            kickRollTime+=StepTime;
        }
        ball.position=spot;
        selectedPoint=new Vector2(spot.x,GoalZ-spot.z);
        if(!momentMatch)keeperBase=Mathf.Clamp(.85f*spot.x/Mathf.Max(.85f,selectedPoint.y),-2.85f,2.85f);
        PoseStriker(0);
        var body=players[0];
        float planted=Ease(t/.8f);
        body.SetPositionAndRotation(Vector3.Lerp(approachStart+strikeMomentum*(t*plantDuration),body.position,planted),
            Quaternion.Slerp(approachFacing,body.rotation,planted));
        float draw=Ease(t/.46f)*(1-Mathf.Pow(Mathf.Clamp01((t-.46f)/.54f),2));
        chest.localRotation*=Quaternion.Euler(7*draw,17*draw,4*draw);
        limbs[0,1].localRotation*=Quaternion.Euler(27*draw,0,0);
        jointsOutfield[0,1].localRotation*=Quaternion.Euler(42*draw,0,0);
        limbs[0,2].localRotation*=Quaternion.Euler(-15*draw,0,-25*draw);
        BlendStride(planted);
    }
}
