using UnityEngine;

public partial class VisionPitch
{
    // Pitch space. Legs occupy slots 0/1, arms 2/3. Even slots start on -X.
    readonly Vector3[] roots=new Vector3[4],joints=new Vector3[4],ends=new Vector3[4];
    Quaternion keeperTilt;
    Vector3 hips,neck,keeperHead;
    float idleTime,recovery;

    void MakeKeeper(){
        keeper=Group("Keeper",transform,Vector3.zero);
        MakePosterKeeper();
    }
    static float Ease(float t)=>Mathf.SmoothStep(0,1,Mathf.Clamp01(t));
    Quaternion KeeperFootRotation(int i)=>Quaternion.Slerp(
        Quaternion.identity,keeperTilt,Mathf.InverseLerp(.09f,.42f,ends[i].y));

    // Equal-length two-link IK. Clamp the endpoint before deriving the joint
    // so neither the visible limb nor its contact volume can stretch.
    void Limb(int i,Vector3 start,Vector3 target,Vector3 bend,float length){
        var delta=Vector3.ClampMagnitude(target-start,length*2-.001f);
        var normal=Vector3.ProjectOnPlane(bend,delta);
        if(normal.sqrMagnitude<.00001f)normal=Vector3.ProjectOnPlane(Vector3.up,delta);
        if(normal.sqrMagnitude<.00001f)normal=Vector3.right;
        roots[i]=start;
        ends[i]=start+delta;
        var mid=start+delta*.5f;
        float radius=Mathf.Sqrt(Mathf.Max(0,length*length-delta.sqrMagnitude*.25f));
        var offset=normal.normalized*radius;
        // Rotate the bend around the limb axis to clear the turf without stretching.
        if(mid.y+offset.y<.09f){
            var lift=Vector3.ProjectOnPlane(Vector3.up,delta).normalized;
            if(lift.y>.001f){
                var tangent=Vector3.Cross(delta,lift).normalized;
                float h=Mathf.Clamp((.09f-mid.y)/lift.y,-radius,radius);
                offset=lift*h+tangent*(Mathf.Sign(Vector3.Dot(tangent,offset))*Mathf.Sqrt(Mathf.Max(0,radius*radius-h*h)));
            }
        }
        joints[i]=mid+offset;
    }

    // Also used when scrubbing. All inputs are shot constants or recorded values.
    void PoseKeeper(){
        var style=KeeperAbility;
        float t=Mathf.Max(0,clock-style.reaction);
        float side=Mathf.Sign(diveX);
        float width=Mathf.Abs(diveX);
        float dive=Ease((width-.28f)/1.40f);
        float push=Ease((t-.035f)/.30f);
        float stretch=Ease((t-.012f)/.21f);
        float high=Ease((diveHeight-.48f)/1.32f);
        float land=Ease((t-.245f-.07f*high)/.30f);
        float recover=Ease((t-.70f)/.55f);
        // A late goal may arrive after the keeper has already started standing.
        // Preserve that pose at the line and never rewind a completed recovery.
        float atLine=outcome=="GOAL"?Ease((arrival-style.reaction-.70f)/.55f):1;
        float grounded=dive*(1-atLine);
        float braceUp=Ease((recovery-1.35f)/.34f);
        float kneel=Ease((recovery-1.59f)/.47f);
        float stand=Ease((recovery-2.06f)/.62f);
        float gettingUp=grounded*braceUp*(1-stand);
        float ordinary=recover;
        recover=Mathf.Lerp(ordinary,Mathf.Lerp(atLine,1,stand),grounded);
        float effort=1-recover;
        float sway=.055f*Mathf.Sin(idleTime*3.8f)*(1-stretch*effort);
        float load=Ease(clock/.16f)*(1-push)*(1-recover);
        float elapsed=Mathf.Max(0,t-style.adjustment*.54f);
        // Accelerate through the plant rather than snapping to full dive speed.
        float travel=style.lateralSpeed*(elapsed<.06f?elapsed*elapsed/.12f:elapsed-.03f);
        float shift=Mathf.Min(width,Mathf.Min(style.lateralRange,travel));
        // Stand over the landing spot instead of sliding back across the goal.
        float settle=grounded*(1-atLine)*stand;
        float x=keeperBase+sway+side*shift*(effort+settle);
        float rise=Mathf.Clamp(diveHeight-1.24f,-.49f,style.jump);
        float y=.81f+.022f*Mathf.Sin(idleTime*7.6f)-load*.12f;
        y+=(rise*stretch+.14f*high*dive*Mathf.Sin(push*Mathf.PI))*effort;
        // A close catch stays upright. A wide dive lands on the leading hip.
        y=Mathf.Lerp(y,.30f,land*dive*effort);
        y+=gettingUp*(.062f+.133f*kneel);
        float lean=side*dive*effort*Mathf.Lerp(Mathf.Lerp(79,63,high),84,land)*push;
        lean*=1-grounded*(.35f*braceUp+.56f*kneel);
        keeperTilt=Quaternion.Euler(-10*(1-dive*push*effort)-gettingUp*23,0,-lean);
        var up=keeperTilt*Vector3.up;
        var right=keeperTilt*Vector3.right;
        hips=new Vector3(x,Mathf.Max(.30f,y),keeperPlane);
        neck=hips+up*.54f;
        keeperHead=neck+up*.19f;
        for(int i=0;i<2;i++){
            float s=i*2-1;
            bool leading=s==side;
            var hip=hips+right*(s*.116f);
            var foot=new Vector3(keeperBase+s*.36f,.07f,hips.z+.07f);
            // Step with the near foot while the far foot supplies the push.
            float step=Ease((t-(leading?.01f:.115f))/.15f);
            foot.x+=side*Mathf.Min(shift,Mathf.Lerp(.83f,.31f,dive))*step*effort;
            foot.x+=side*shift*settle;
            foot.y+=.055f*Mathf.Sin(Mathf.PI*step)*effort;
            var trail=hip-up*(leading?.68f:.84f)+right*s*.14f+Vector3.forward*(leading?.25f:.06f);
            trail.y=Mathf.Max(.08f,Mathf.Lerp(trail.y,.09f,land));
            float airborne=dive*Ease((t-(leading?.04f:.105f))/.19f)*effort;
            var ankle=Vector3.Lerp(foot,trail,airborne);
            float plant=Ease((recovery-(leading?1.54f:1.68f))/.39f);
            var tucked=new Vector3(x+s*.26f,.08f,hips.z+(leading?-.32f:.44f));
            ankle=Vector3.Lerp(ankle,tucked,grounded*plant*(1-stand));
            var kneeBend=Vector3.back;
            if(!leading)kneeBend+=Vector3.down*(gettingUp*kneel*1.45f);
            Limb(i,hip,ankle,kneeBend,.45f);
            var shoulder=neck+right*(s*.235f);
            var ready=shoulder+new Vector3(s*.30f,-.35f+.035f*Mathf.Sin(idleTime*5+s),-.32f);
            var catchPoint=shoulder+new Vector3(s*.13f,Mathf.Clamp(diveHeight-shoulder.y,-.61f,.64f),-.24f);
            // Both gloves converge ahead of the face. The lower hand leads.
            float saveY=Mathf.Clamp(diveHeight,keeperHead.y-.24f,keeperHead.y+.04f);
            var extension=new Vector3(keeperHead.x+side*(leading?.49f:.33f),
                saveY+(leading?0:.17f),shoulder.z-(leading?.19f:.26f));
            var hand=Vector3.Lerp(ready,Vector3.Lerp(catchPoint,extension,dive),stretch*effort);
            // Bring the upper glove down to brace as the torso rolls to ground.
            float bracing=Ease((land-.52f)/.48f)*dive*effort;
            var brace=shoulder+new Vector3(side*(leading?.51f:.04f),0,-.30f);
            brace.y=.13f;
            hand=Vector3.Lerp(hand,brace,bracing);
            var support=shoulder+new Vector3(.15f*s,-.62f,-.19f);
            hand=Vector3.Lerp(hand,Vector3.Lerp(support,ready,stand),grounded*braceUp);
            hand.y=Mathf.Max(.13f,hand.y);
            var bend=Vector3.Lerp(new Vector3(s*.45f,-1,.4f),new Vector3(0,leading?-1:1,.55f),dive*stretch*effort);
            bend=Vector3.Lerp(bend,new Vector3(s*.35f,.45f,1),bracing);
            Limb(i+2,shoulder,hand,bend,.345f);
        }
        SyncPosterKeeper();
    }
    void RestKeeper(float dt){
        idleTime+=dt;
        if(outcome!=""){
            recovery+=dt;
            clock+=dt;
        }
        if(keeperOn)PoseKeeper();
    }
}
