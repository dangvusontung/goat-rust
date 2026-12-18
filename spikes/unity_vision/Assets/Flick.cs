using UnityEngine;

public partial class VisionPitch
{
    Vector2 carryInput,flickOrigin,flickLast;
    Vector2 DuelStick=>new Vector2(HudLeft+90,306);
    int carryFinger=-1,flickFinger=-1;
    float flickStart,flickArea;
    readonly Vector2[] strokePoints=new Vector2[48];
    int strokeCount;
    float freeAimX,dragStartX;
    bool turningKick,strokeLocked;
    void SetFreeAim(float x){
        freeAimX=Mathf.Clamp(x,-6,6);
        aim=new Vector2(freeAimX,Bar*.5f);
        PoseRunUp(0);
    }

    void CancelFlick(int id=-1){
        if(id==-1 || id==sprintFinger)sprintFinger=-1;
        if(id==-1 || id==carryFinger){
            carryFinger=-1;
            carryInput=Vector2.zero;
        }
        if(id==-1 || id==flickFinger){
            flickFinger=-1;
            turningKick=strokeLocked=false;
            flickLast=Vector2.zero;
            flickArea=0;
        }
    }

    Vector2 DuelScreen(Vector3 world){
        var uv=cam.WorldToViewportPoint(world);
        return new Vector2(uv.x*W,(1-uv.y)*400);
    }

    void FlickInput(int id,Vector2 p,bool down,bool up){
        if(id<0)return;
        if(!freeKick && SprintInput(id,p,down,up))return;
        if(down){
            CancelFlick(id);
            // Lock roles on touch-down, even if the stick is released mid-shot.
            if(freeKick || (carryFinger>=0 && !SprintHeld) || Vector2.Distance(p,DuelScreen(ball.position))<=36){
                if(flickFinger!=-1)return;
                flickFinger=id;flickOrigin=p;flickStart=Time.unscaledTime;
                dragStartX=freeAimX;
                strokeCount=1;strokePoints[0]=p;
            }else if(Vector2.Distance(p,DuelStick)<=68){
                carryFinger=id;
            }
        }
        if(id==carryFinger){
            if(up){CancelFlick(id);return;}
            Vector2 offset=p-DuelStick;
            offset.y=-offset.y;
            carryInput=offset.normalized*Mathf.InverseLerp(4,43,offset.magnitude);
            return;
        }
        if(id!=flickFinger)return;

        // Twice the signed area between the stroke and its chord. In screen
        // coordinates an upward stroke finishing towards the right is positive.
        Vector2 delta=p-flickOrigin;
        if(freeKick){
            if(!strokeLocked && delta.sqrMagnitude>=16*16){
                strokeLocked=true;
                turningKick=Mathf.Abs(delta.x)>2.4f*Mathf.Abs(delta.y);
            }
            if(turningKick){
                SetFreeAim(dragStartX+delta.x*.025f);
                if(up)CancelFlick(id);
                return;
            }
        }
        flickArea+=flickLast.x*delta.y-flickLast.y*delta.x;
        flickLast=delta;
        if(strokeCount<strokePoints.Length && (p-strokePoints[strokeCount-1]).sqrMagnitude>=16)strokePoints[strokeCount++]=p;
        if(!up)return;
        float bend=Mathf.Clamp(flickArea/Mathf.Max(1,delta.sqrMagnitude),-.5f,.5f);
        CancelFlick(id);
        float length=delta.magnitude;
        if(length<30 || -delta.y<length*.45f || flying || replaying)return;

        float pace=length/Mathf.Max(.04f,Time.unscaledTime-flickStart);
        strength=Mathf.Lerp(.2f,1,Mathf.InverseLerp(100,950,pace));
        // The line from the ball to the goal centre is the neutral stroke.
        float targetX=freeKick?freeAimX:0;
        var goalPixel=DuelScreen(new Vector3(targetX,Bar*.5f,GoalZ));
        var basePixel=DuelScreen(ball.position);
        var centre=goalPixel-basePixel;
        float height=Mathf.Max(35,-centre.y);
        float lift=Mathf.Clamp01(.39f+(-delta.y-height)/165);
        float pixelsPerMetre=Mathf.Abs(DuelScreen(new Vector3(targetX+1,Bar*.5f,GoalZ)).x-goalPixel.x);
        float lateralSwipe=freeKick?delta.x:delta.x-centre.x*(-delta.y/height);
        aim=new Vector2(Mathf.Clamp(targetX+lateralSwipe/Mathf.Max(1,pixelsPerMetre),-6,6),Mathf.Lerp(Radius,3.1f,lift));
        technique=Mathf.Abs(bend)<.105f?0:bend>0?2:1;
        float side=technique==0?0:-Mathf.Sign(bend)*Mathf.InverseLerp(.105f,.5f,Mathf.Abs(bend))*.7f;
        contact=new Vector2(side,Mathf.Lerp(.21f,-.07f,lift));
        FireFlick();
    }

    void DrawFlick(){
        if(flickFinger>=0 && !turningKick){
            var center=DuelScreen(ball.position);
            for(int i=1;i<=strokeCount;i++){
                var a=strokePoints[i-1];
                var b=i==strokeCount?flickOrigin+flickLast:strokePoints[i];
                int n=Mathf.Clamp(Mathf.CeilToInt((b-a).magnitude/3),1,32);
                for(int j=0;j<n;j++)Spot(Vector2.Lerp(a,b,j/(float)n),3,HudCream);
            }
            for(int i=0;i<16;i++){
                float angle=i*Mathf.PI/8;
                Spot(center+new Vector2(Mathf.Cos(angle),Mathf.Sin(angle))*24,3,HudGold);
            }
        }
        bool active=carryFinger>=0;
        if(freeKick)return;
        DrawSprint();
        var centerStick=DuelStick;
        var knob=centerStick+new Vector2(carryInput.x,-carryInput.y)*42;
        if(active){
            float push=carryInput.magnitude;
            var mode=SprintHeld && push>0?"SPRINT":push>.42f?"CHẠY":"RÊ CHẬM";
            var labelBox=new Rect(centerStick.x-48,centerStick.y-92,96,23);
            HudPaper(labelBox,HudInk);HudType(labelBox,mode,SprintHeld && push>0?HudGold:HudCream,12);
        }
        Spot(centerStick,124,active?HudGold:new Color(1,.94f,.79f,.4f));
        Spot(centerStick,119,new Color(.02f,.115f,.13f,.8f));
        for(int i=0;i<8;i++){
            float angle=i*Mathf.PI/4;
            Spot(centerStick+new Vector2(Mathf.Cos(angle),Mathf.Sin(angle))*51,i%2==0?5:3,HudCream);
        }
        Spot(knob,43,HudInk);
        Spot(knob,38,active?HudGold:HudCream);
    }
}
