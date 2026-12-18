using UnityEngine;

public partial class VisionPitch
{
    // Hip pitch and knee flexion (degrees), sampled every eighth of a gait cycle.
    // Contact, compression, push, toe-off, heel recovery, passing, drive, extension.
    static readonly Vector2[] walkKeys={
        new Vector2(-23,10),new Vector2(-19,18),new Vector2(-6,12),new Vector2(8,7),
        new Vector2(16,12),new Vector2(-3,49),new Vector2(-29,53),new Vector2(-34,27)
    };
    static readonly Vector2[] runKeys={
        new Vector2(-32,13),new Vector2(-17,33),new Vector2(17,24),new Vector2(27,57),
        new Vector2(6,96),new Vector2(-34,107),new Vector2(-64,84),new Vector2(-55,38)
    };

    static readonly Vector2[] sprintKeys={
        new Vector2(-29,16),new Vector2(-12,40),new Vector2(25,23),new Vector2(36,51),
        new Vector2(12,105),new Vector2(-39,119),new Vector2(-77,92),new Vector2(-58,41)
    };

    static Vector2 GaitSample(Vector2[] keys,float phase){
        float frame=Mathf.Repeat(phase*4/Mathf.PI,8);
        int i=(int)frame;
        float t=frame-i;
        var a=keys[(i+7)&7];
        var b=keys[i&7];
        var c=keys[(i+1)&7];
        var d=keys[(i+2)&7];
        return b+.5f*t*((c-a)+t*((2*a-5*b+4*c-d)+t*(3*(b-c)+d-a)));
    }

    static Vector2 RunningLeg(float phase,float effort,float sprint){
        var angles=Vector2.Lerp(GaitSample(walkKeys,phase),GaitSample(runKeys,phase),Mathf.InverseLerp(.24f,.93f,effort));
        angles=Vector2.Lerp(angles,GaitSample(sprintKeys,phase),sprint);
        return Vector2.Lerp(new Vector2(-7,14),angles,Mathf.Clamp01(effort*4));
    }

    static float SoleOffset(Vector2 angles){
        // Boot and shin are one bone. Use the lower of heel and toe as the pivot.
        float thigh=angles.x*Mathf.Deg2Rad;
        float shin=(angles.x+angles.y)*Mathf.Deg2Rad;
        float edge=shin>0?.216f:-.09f;
        return .435f*Mathf.Cos(thigh)+.486f*Mathf.Cos(shin)+edge*Mathf.Sin(shin)-.93f;
    }

    float RunningHipOffset(float phase,float effort,float sprint=0){
        float support=Mathf.Max(SoleOffset(RunningLeg(phase,effort,sprint)),SoleOffset(RunningLeg(phase+Mathf.PI,effort,sprint)));
        float flight=Mathf.InverseLerp(.32f,1,effort);
        // Keep the pelvis from following the tucked heel during the airborne phase.
        float arc=Mathf.Sin(phase-.78f*Mathf.PI);
        return Mathf.Max(support,Mathf.Lerp(-.052f,.055f-.035f*sprint-.13f*arc*arc,flight));
    }

    void PoseRunningLimbs(float phase,float effort,float lean,float acceleration,float sprint=0){
        float swing=Mathf.Cos(phase-.16f);
        float weight=Mathf.Clamp01(effort*4);
        float drive=weight*(.45f+.55f*effort);
        chest.localRotation=Quaternion.Euler(5+effort*10+acceleration*7+sprint*9,
            -swing*(drive*12+sprint*6),-lean*13+Mathf.Sin(phase)*weight*2);
        for(int i=0;i<2;i++){
            float side=i*2-1;
            var leg=RunningLeg(phase+i*Mathf.PI,effort,sprint);
            limbs[0,i].localRotation=Quaternion.Euler(leg.x,0,0);
            jointsOutfield[0,i].localRotation=Quaternion.Euler(leg.y,0,0);
            float arm=-side*swing;
            float spread=14+sprint*6+6*Mathf.Abs(lean)+3*arm*drive;
            limbs[0,i+2].localRotation=Quaternion.Euler(10+drive*(9+arm*38)+sprint*(arm*21-5),0,side*spread);
            jointsOutfield[0,i+2].localRotation=Quaternion.Euler(-24-drive*(52-12*arm)-sprint*14,0,-side*8);
        }
    }
}
