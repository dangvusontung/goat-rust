using UnityEngine;

public partial class VisionPitch {
    bool duel,priorKeeper;
    int exitTouch=-1,priorLocation;
    Vector2 priorPoint,priorAim,priorContact;
    int priorTechnique;
    float hintUntil;

    void StartDuel(bool wall=false,bool defended=false){
        hasMarker=defended && !wall;
        freeKick=wall;freeSpot=0;freeAimX=0;
        carryResult="";
        strikeMomentum=Vector3.zero;
        Release();
        priorKeeper=keeperOn;priorPoint=selectedPoint;priorLocation=location;
        priorAim=aim;priorContact=contact;priorTechnique=technique;
        keeperOn=true;
        StartTraining(true);
        duel=true;
        hintUntil=Time.unscaledTime+4;
        ResetDuel();
    }
    void ResetDuel(){
        Release();
        PlacePoint(freeKick?freeSpots[freeSpot]:new Vector2(5,19),-1);
        aim=new Vector2(0,1);
        SetupWall();
        if(freeKick)SetFreeAim(freeAimX);else BeginCarry();
        ResetMarker();
    }
    void LeaveDuel(){
        if(replaying)ExitReplay();
        hasMarker=false;
        ResetMarker();
        takingRun=false;Release();freeKick=false;SetupWall();duel=false;keeperOn=priorKeeper;
        aim=priorAim;technique=priorTechnique;contact=priorContact;
        keeper.gameObject.SetActive(keeperOn);
        PlacePoint(priorPoint,priorLocation);
        Go(Page.Menu);
    }
    void FireFlick(){
        if(!duel||takingRun||replaying||flying||outcome!="")return;
        CancelFlick();
        if(freeKick){takingRun=true;runElapsed=0;return;}
        StartRunningKick();
    }
    void DuelTouch(int id,Vector2 p,bool down,bool up){
        if(takingRun)return;
        if(carryResult!="" && !freeKick && !viewingHighlight){if(down)ResetDuel();return;}
        if(replaying){
            ReplayInput(id,p,down,up);
            if(!replaying){if(viewingHighlight)CloseHighlight();else ResetDuel();}
            return;
        }
        if(down && SaveTap(p))return;
        if(freeKick && down && !flying && outcome=="" && FreeSpotTab.Contains(p)){
            freeSpot=(freeSpot+1)%freeSpots.Length;freeAimX=0;ResetDuel();return;
        }
        if(down && carryFinger<0 && p.y<47)exitTouch=id;
        if(id==exitTouch){
            if(up){
                exitTouch=-1;
                if(p.y>125)LeaveDuel();
            }
            return;
        }
        if(flying)return;
        if(outcome!=""){
            if(down && recovery>.22f){
                if(p.x>W*.5f)BeginReplay();
                else ResetDuel();
            }
            return;
        }
        FlickInput(id,p,down,up);
    }
    void UpdateDuel(float dt){
        if(Input.GetKeyDown(KeyCode.Escape)){if(viewingHighlight)CloseHighlight();else LeaveDuel();return;}
        if(carryResult!="" && !freeKick && !viewingHighlight)return;
        if(takingRun){RunUpStep(dt);return;}
        if(replaying||flying||outcome!="")AdvanceShot(dt);
        else if(freeKick)RestKeeper(dt);
        else StepCarry(carryInput,dt);
    }
    void FlightTrail(){
        // Use recorded positions so the line follows actual deflections and bounce.
        int last=clip.Count-1;
        if(!flying){
            while(last>0 && clip[last].time>arrival+.38f)last--;
        }
        if(last<1)return;
        var previous=DuelScreen(clip[0].position);
        for(int i=1;i<=last;i++){
            var sample=clip[i];
            var next=DuelScreen(sample.position);
            float distance=(next-previous).magnitude;
            if(distance<.95f && i<last)continue;
            Color ink=keeperHitTime>=0 && sample.time>=keeperHitTime?HudCoral:HudGold;
            ink.a=.46f+.4f*i/last;
            int n=Mathf.Clamp(Mathf.CeilToInt(distance/1.05f),1,20);
            for(int j=0;j<n;j++)Spot(Vector2.Lerp(previous,next,j/(float)n),1.45f,ink);
            previous=next;
        }
        if(keeperHitTime>=0){
            var hit=DuelScreen(keeperHitPoint);
            Spot(hit,9,HudInk);Spot(hit,6,HudCream);Spot(hit,3,HudCoral);
        }
    }
    void DuelHud(){
        if(takingRun)return;
        if(carryResult!="" && !freeKick && !viewingHighlight){Tag(new Rect(HudCenter-120,18,240,34),carryResult+"   ·   Chạm để đá lại",true);return;}
        if(replaying){ReplayHud();return;}
        if(flying||outcome!="")FlightTrail();
        if(flying)return;
        if(outcome=="")DrawFlick();
        if(outcome!="")DrawSave();
        else if(freeKick){
            Tag(FreeSpotTab,freeLabels[freeSpot]+"   ›",false,12);
            Sight(DuelScreen(new Vector3(freeAimX,Bar*.5f,GoalZ)));
        }
        if(outcome=="" && Time.unscaledTime>hintUntil)return;
        string line=outcome==""?"Giữ SPRINT để tăng tốc   ·   Vuốt lên từ nút để sút"
            :MatchNotice(outcome)+"     ·     Chạm trái đá tiếp   /   Phải xem lại";
        if(hasMarker && outcome=="")line="Đổi hướng vượt trung vệ   ·   Vuốt lên để sút";
        if(freeKick && outcome=="")line="Kéo ngang ngắm góc   ·   Vuốt lên để sút";
        var r=new Rect(HudCenter-198,13,396,25);
        HudPaper(r,HudInk);
        HudType(r,line,HudCream,12);
    }
}
