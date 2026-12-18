using UnityEngine;

public partial class VisionPitch
{
    // Tuning for the practice drill. A profile is fixed from Ready through replay.
    int keeperProfile;
    readonly struct KeeperStyle
    {
        public readonly float reaction, adjustment, lateralSpeed, lateralRange, jump;
        public KeeperStyle(float reaction, float adjustment, float lateralSpeed, float lateralRange, float jump){
            this.reaction=reaction;
            this.adjustment=adjustment;
            this.lateralSpeed=lateralSpeed;
            this.lateralRange=lateralRange;
            this.jump=jump;
        }
    }
    static readonly KeeperStyle[] keeperStyles={
        // Reaction and adjustment in seconds, speed in m/s, displacement in metres.
        new KeeperStyle(.190f,.070f,5.45f,2.27f,.53f), // Balanced
        new KeeperStyle(.218f,.054f,5.10f,2.42f,.60f), // Wall
        new KeeperStyle(.151f,.040f,6.35f,2.12f,.56f), // Cat
        new KeeperStyle(.177f,.104f,5.20f,2.26f,.48f)  // Reader
    };
    KeeperStyle KeeperAbility=>keeperStyles[keeperProfile];

    void ResetKeeperAI(){
        diveX=diveHeight=0;
        PoseKeeper();
        CaptureKeeperZones(0);
    }

    void UpdateKeeperAI(Vector3 ballPos,Vector3 ballVelocity,float dt){
        var style=KeeperAbility;
        float t=clock-style.reaction;
        // Project the observed flight onto the keeper plane. No aim, spin or
        // future trajectory is available to the keeper. Commit at take-off.
        if(t>=0 && t<style.adjustment && ballVelocity.z>.1f){
            float remaining=Mathf.Max(0,(keeperPlane-ballPos.z)/ballVelocity.z);
            float predictedX=ballPos.x+remaining*ballVelocity.x-keeperBase;
            float predictedY=ballPos.y+remaining*(ballVelocity.y-4.905f*remaining);
            predictedY=Mathf.Clamp(predictedY,Radius,Bar+.45f);
            if(t<dt){
                diveX=predictedX;
                diveHeight=predictedY;
            }else{
                // A small correction is possible with feet on the ground, but
                // the first lateral read cannot reverse once the push begins.
                if(diveX*predictedX>=0 || Mathf.Abs(diveX)<.10f)
                    diveX=Mathf.MoveTowards(diveX,predictedX,style.lateralSpeed*dt);
                diveHeight=Mathf.MoveTowards(diveHeight,predictedY,4f*dt);
            }
        }
        PoseKeeper();
        CaptureKeeperZones(dt);
    }
}
