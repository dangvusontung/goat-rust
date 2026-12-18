using UnityEngine;

public partial class VisionPitch {
    bool takingRun;
    float runElapsed;
    const float ApproachTime=.89f;

    void RunUpStep(float dt){
        runElapsed+=dt;
        RestKeeper(dt);
        float duration=freeKick?ApproachTime:plantDuration;
        float t=Mathf.Clamp01(runElapsed/duration);
        if(freeKick)PoseRunUp(t);
        else { PlantForKick(t);FollowCarry(dt); }
        if(!takingRun || runElapsed<duration)return;
        takingRun=false;
        Shoot();
        PoseStriker(0);
        AdvanceShot(runElapsed-duration);
    }

    void PoseRunUp(float t){
        // Three accelerating steps from the left, with a planted left foot at the strike.
        float distance=t*(.55f+.45f*t);
        float plant=Ease((t-.78f)/.14f);
        float travel=Mathf.Lerp(distance,1,plant);
        float phase=(distance*3+1)*Mathf.PI;
        float run=Ease(t/.14f)*(1-plant);
        PoseRunningLimbs(phase,run*.72f,0,.45f*run);
        RememberStride();
        float wind=Ease((t-.65f)/.20f)*(1-Mathf.Pow(Mathf.Clamp01((t-.85f)/.15f),2));
        float line=Mathf.Lerp(freeAimX,aim.x,Ease(t));
        var facing=Quaternion.LookRotation(new Vector3(line-spot.x,0,GoalZ-spot.z));
        var offset=new Vector3(-.19f-.83f*(1-travel),RunningHipOffset(phase,run*.72f)*run,-.36f-2.45f*(1-travel));
        players[0].SetPositionAndRotation(spot-Vector3.up*Radius+facing*offset,
            facing*Quaternion.Euler(0,18*(1-plant),0));
        chest.localRotation=Quaternion.Euler(6+10*run+9*wind,22*wind,4+7*wind);
        limbs[0,0].localRotation=Quaternion.Euler(-8,0,-5);
        limbs[0,1].localRotation=Quaternion.Euler(-9+37*wind,0,0);
        jointsOutfield[0,0].localRotation=Quaternion.Euler(14,0,0);
        jointsOutfield[0,1].localRotation=Quaternion.Euler(10+53*wind,0,0);
        limbs[0,2].localRotation=Quaternion.Euler(5-20*wind,0,-28-35*wind);
        limbs[0,3].localRotation=Quaternion.Euler(-5+20*wind,0,26+9*wind);
        for(int i=0;i<2;i++)jointsOutfield[0,2+i].localRotation=Quaternion.Euler(-30+6*i-30*run,0,0);
        BlendStride(Mathf.Max(1-Ease(t/.14f),Ease((t-.62f)/.22f)));
        FaceTarget(freeAimX,2.45f*(1-Ease(t)));
    }
}
