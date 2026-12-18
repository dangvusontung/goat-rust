using UnityEngine;

public partial class VisionPitch {
    Vector2 SprintPad=>new Vector2(HudRight-79,302);
    int sprintFinger=-1;
    Vector2 sprintOrigin;
    float lastHoldTime;
    bool SprintHeld=>sprintFinger>=0;

    // Keep the same thumb for the shot. Time spent holding the button
    // must not dilute the speed of the following flick.
    bool SprintInput(int id,Vector2 p,bool down,bool up){
        if(down && !SprintHeld && flickFinger<0 && Vector2.Distance(p,SprintPad)<=52){
            sprintFinger=id;
            sprintOrigin=p;
            lastHoldTime=Time.unscaledTime;
        }
        if(id!=sprintFinger)return false;
        var delta=p-sprintOrigin;
        if(carryFinger>=0 && -delta.y>=38 && -delta.y>Mathf.Abs(delta.x)*.6f){
            sprintFinger=-1;
            flickFinger=id;
            flickOrigin=sprintOrigin;
            flickStart=lastHoldTime;
            flickLast=Vector2.zero;
            flickArea=0;
            strokeCount=1;
            strokePoints[0]=sprintOrigin;
            return false;
        }
        if(delta.sqrMagnitude<12*12)lastHoldTime=Time.unscaledTime;
        if(up)sprintFinger=-1;
        return true;
    }

    void DrawSprint(){
        var center=SprintPad;
        var ink=SprintHeld?HudInk:HudCream;
        Spot(center+Vector2.up*3,98,HudShadow);
        Spot(center,98,SprintHeld?HudCream:HudGold);
        Spot(center,93,SprintHeld?HudGold:new Color(.02f,.13f,.15f,.94f));
        var saved=GUI.matrix;
        // Paired forward chevrons in the same print palette as the stick.
        for(int k=0;k<2;k++){
            var pivot=center+new Vector2(0,-24+k*12);
            for(int side=-1;side<=1;side+=2){
                GUIUtility.RotateAroundPivot(-side*31,pivot);
                Fill(new Rect(pivot.x+(side<0?0:-19),pivot.y-3,20,6),ink);
                GUI.matrix=saved;
            }
        }
        HudType(new Rect(center.x-42,center.y+5,84,24),"SPRINT",ink,15);
    }
}
