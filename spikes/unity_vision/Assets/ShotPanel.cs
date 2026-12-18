using UnityEngine;

public partial class VisionPitch
{
    Rect ShotsTab=>new Rect(HudLeft,195,100,37);
    Rect BackTab=>new Rect(HudLeft,15,86,37);
    int keeperFinger=-1;
    float keeperPress;
    static readonly string[] KeeperNames={"CÂN BẰNG","BỨC TƯỜNG","MÈO RỪNG","ĐỌC TÌNH HUỐNG"};
    Rect KeeperTab=>new Rect(HudRight-122,15,122,37);
    float BootScale=>Mathf.Clamp((HudRight-HudLeft-355)/280,.73f,1);
    Rect Strike=>new Rect(HudRight-161*BootScale,381-220*BootScale,124*BootScale,220*BootScale);
    Vector2 Disc=>new Vector2(Mathf.Min(W*.5f+83,Strike.x-DiscRadius-16),317);
    float DiscRadius=>62*BootScale;
    int bootFinger=-1;
    float pressedAt;
    const float FullCharge=.88f;
    float Load=>Mathf.Clamp01((Time.unscaledTime-pressedAt)/FullCharge);
    Texture2D[] boots;
    int shotFinger=-1,dragMode;
    static readonly string[] Vietnamese={"Mu bàn chân","Lòng trong","Má ngoài","Chích mũi","Đánh gót"};
    Texture2D panelBall,marker;

    void ShotInput(int id,Vector2 p,bool down,bool up){
        if(replaying){ReplayInput(id,p,down,up);return;}
        if(keeperFinger>=0){
            if(up && id==keeperFinger){
                keeperFinger=-1;
                if(KeeperTab.Contains(p)){
                    if(Time.unscaledTime-keeperPress>=.45f){keeperProfile=(keeperProfile+1)%KeeperNames.Length;keeperOn=true;}
                    else keeperOn=!keeperOn;
                    keeper.gameObject.SetActive(keeperOn);Ready();
                }
            }else if(up && id==shotFinger)shotFinger=-1;
            return;
        }
        if(down && SaveTap(p))return;
        if(down && outcome!="" && ReplayButton.Contains(p)){BeginReplay();return;}
        if(up){
            if(id==shotFinger)shotFinger=-1;
            if(id==bootFinger){strength=Load;bootFinger=-1;Shoot();}
            return;
        }
        if(down && BackTab.Contains(p)){SetShooting(false);return;}
        if(flying||bootFinger>=0)return;
        if(down){
            if(PlayerTab.Contains(p)){strikerIndex=(strikerIndex+1)%(squad.Length+(summary==null?0:1));Ready();return;}
            if(MapZoom.Contains(p)){fullMap=!fullMap;return;}
            if(AngleMap.Contains(p)){ChoosePin(p,true);shotFinger=id;dragMode=2;return;}
            if(KeeperTab.Contains(p)){keeperFinger=id;keeperPress=Time.unscaledTime;return;}
            int zone=BootHit(p);
            if(zone>=0){
                technique=zone;
                Ready();bootFinger=id;pressedAt=Time.unscaledTime;return;
            }
            if(outcome!="")Ready();
            if((p-Disc).magnitude<DiscRadius+4)dragMode=1;

            else if(p.y>53 && p.y<246)dragMode=3;
            else return;
            shotFinger=id;
        }
        if(shotFinger!=id)return;
        if(dragMode==2){ChoosePin(p,false);shotFinger=id;return;}
        if(dragMode==1)contact=Vector2.ClampMagnitude(new Vector2(p.x-Disc.x,Disc.y-p.y)/DiscRadius,.98f);
        if(dragMode==3){
            var ray=cam.ViewportPointToRay(new Vector3(p.x/W,1-p.y/400,0));
            var target=ray.GetPoint((GoalZ-ray.origin.z)/ray.direction.z);
            aim=new Vector2(Mathf.Clamp(target.x,-6f,6f),Mathf.Clamp(target.y,.12f,3.5f));
        }
    }
    void Spot(Vector2 p,float size,Color color){
        GUI.color=color;GUI.DrawTexture(Center(p,size),marker);GUI.color=Color.white;
    }
    void ShotHud(){
        if(!panelBall){panelBall=DiscTexture(true);boots=BootArt();}
        if(replaying){ReplayHud();return;}
        if(outcome!=""){Tag(ReplayButton,"XEM LẠI    ›",true,14);DrawSave();}
        DrawAngles();
        PlayerHud();
        Tag(BackTab,"3  v  3");
        var tab=KeeperTab;
        Tag(tab,"",keeperOn);
        var ink=keeperOn?HudInk:HudCream;
        HudType(new Rect(tab.x,tab.y+1,122,19),keeperOn?KeeperNames[keeperProfile]:"THỦ MÔN TẮT",ink,12);
        HudType(new Rect(tab.x,tab.y+18,122,16),"Giữ đổi thủ môn",ink,10);
        if(keeperFinger>=0)HudPaper(new Rect(tab.x,tab.yMax-3,122*Mathf.Clamp01((Time.unscaledTime-keeperPress)/.45f),3),ink);
        float width=Mathf.Min(HudRight-HudLeft-295,198);
        HudScore(new Rect(Mathf.Max(HudMenu.xMax+6,HudCenter-width*.5f),15,width,37),$"{goals}  BÀN",$"{attempts}  CÚ SÚT");
        for(int i=0;i<pathCount;i++){
            var uv=cam.WorldToViewportPoint(path[i]);
            if(uv.z>0 && uv.y>.35f && uv.y<.86f)Spot(new Vector2(uv.x*W,(1-uv.y)*400),2,new Color(1,1,1,.72f));
        }
        if(!flying && outcome==""){
            var uv=cam.WorldToViewportPoint(new Vector3(aim.x,aim.y,GoalZ));
            var p=new Vector2(uv.x*W,(1-uv.y)*400);
            Sight(p);
            Tag(new Rect(HudCenter-96,215,192,27),"Chạm khung thành để ngắm",false,13);
        }else if(outcome!=""){
            Tag(new Rect(HudCenter-105,212,210,35),MatchNotice(outcome)+"    /    "+Mathf.RoundToInt(launchSpeed*3.6f)+" km/h",outcome=="GOAL",16);
        }
        if(!flying){
            var disc=Disc;
            float diameter=DiscRadius*2;
            GUI.color=HudShadow;
            GUI.DrawTexture(new Rect(disc.x-DiscRadius,disc.y+DiscRadius-13,diameter,19),marker);
            GUI.color=Color.white;
            Spot(disc,diameter+5,HudInk);
            GUI.DrawTexture(Center(disc,diameter),panelBall);
            Sight(disc+new Vector2(contact.x,-contact.y)*DiscRadius);
        }
        bool held=bootFinger>=0;
        GUI.DrawTexture(Strike,boots[held||outcome!=""||flying?technique+1:0]);
        float load=held?Load:outcome!=""||flying?strength:0;
        var legend=new Rect(Mathf.Min(HudRight-154,Strike.center.x-77),Strike.y-39,154,30);
        Tag(legend,held||flying||outcome!=""?Vietnamese[technique]+"   "+Mathf.RoundToInt(load*100)+"%":"Giữ vùng giày để sút",held,13);
        if(held){
            Fill(new Rect(legend.x,legend.yMax,legend.width,5),HudInk);
            Fill(new Rect(legend.x,legend.yMax,legend.width*load,5),load>.9f?HudCoral:HudGold);
        }
    }
#if UNITY_EDITOR
    public void ShotTests(){
        SetShooting(true);
        string Fire(float x,float y,float power,int style,Vector2 point){
            aim=new Vector2(x,y);strength=power;technique=style;contact=point;
            Shoot();for(int i=0;i<260&&flying;i++)AdvanceShot(.02f);
            return outcome;
        }
        void Check(bool ok,string msg){if(!ok)throw new System.Exception("Shot test "+msg+": "+outcome);}
        var flow=Vector3.forward*27;
        var spin=Vector3.up*(.18f*flow.magnitude/Radius);
        var air=AirAcceleration(flow,spin);
        Check(Mathf.Abs(air.x/(AeroScale*flow.sqrMagnitude)-.25f)<.001f,"side force reference");
        Check(air.z<0 && Mathf.Abs(air.x+AirAcceleration(flow,-spin).x)<.001f,"drag and spin sign");
        Check(AirAcceleration(flow,Vector3.back*40).x==0,"axial spin");
        Check(AirAcceleration(flow,Vector3.left*40).y>0,"backspin lift");
        var back=Vector3.left*50;
        var top=-back;
        var vb=new Vector3(0,-4,6);
        var vt=vb;
        var pb=Vector3.up*Radius;
        var pt=pb;
        StepBall(ref pb,ref vb,ref back);
        StepBall(ref pt,ref vt,ref top);
        Check(vb.y>0 && vb.z<vt.z && vt.z<=6,"spin on bounce");
        var rolling=Vector3.forward*10;
        var rotation=Vector3.right*(10/Radius);
        for(int i=0;i<240;i++)StepBall(ref pt,ref rolling,ref rotation);
        Check(Mathf.Abs(rolling.z-rotation.x*Radius)<.001f && rolling.z>7 && rolling.z<7.3f,"rolling");
        Check(Fire(0,1,.8f,0,Vector2.zero)=="SAVED","keeper");
        Check(Fire(3,1,.95f,0,Vector2.zero)=="GOAL","corner");
        Capture("Build/Push.png");
        AdvanceShot(.15f);Capture("Build/Dive.png");
        Check(hips.x>1,"follow through");
        AdvanceShot(.31f);Capture("Build/Land.png");
        Check(hips.y<.45f,"landing");
        float landedAt=hips.x;
        AdvanceShot(.85f);
        Check(hips.y<.37f && Mathf.Abs(hips.x-landedAt)<.08f,"goal hold");
        AdvanceShot(.30f);
        Check(hips.y>.32f && hips.y<.42f && neck.y>hips.y+.15f,"goal brace");
        AdvanceShot(.44f);
        Check(hips.y>.45f && hips.y<.55f && joints[0].y<.17f,"goal kneel");
        AdvanceShot(.65f);
        Check(Mathf.Abs(hips.x-landedAt)<.10f && hips.y>.74f && ends[0].y<.10f && ends[1].y<.10f,"goal rise");
        Check(Fire(-3,1,.95f,0,Vector2.zero)=="GOAL","left corner");
        AdvanceShot(.15f);Check(hips.x< -1,"left dive");
        Check(Fire(0,1,.8f,0,Vector2.zero)=="SAVED","parry");
        float z=ball.position.z;AdvanceShot(.2f);Check(ball.position.z<z,"parry direction");
        keeperOn=false;keeper.gameObject.SetActive(false);
        Check(Fire(0,1,.8f,0,Vector2.zero)=="GOAL","open");
        AdvanceShot(.12f);Check(netHit && ball.position.z>GoalZ+Depth,"net pocket");
        Capture("Build/Impact.png");
        Check(System.Array.Exists(deformed,v=>v.z>Depth+.2f),"net flex");
        AdvanceShot(.4f);Check(ball.position.z<GoalZ+Depth-Radius && speed.z<0,"rebound");
        AdvanceShot(1.5f);Check(!System.Array.Exists(deformed,v=>v.z>Depth+.001f),"net settled");
        Check(Fire(0,1,1,0,Vector2.down*.8f)=="OVER","lift");
        Check(Fire(4.5f,1,1,0,Vector2.zero)=="WIDE","wide");
        Check(Fire(3.7f,1,.85f,0,Vector2.zero)=="POST","woodwork");
        Check(speed.z<0,"post rebound");
        Check(Fire(0,2.25f,.8f,0,Vector2.zero)=="CROSSBAR","bar");
        Fire(0,1,.8f,0,Vector2.up*.8f);Check(ball.position.y<.4f,"low strike");
        Fire(0,1,.8f,1,Vector2.zero);Check(ball.position.x<-.5f,"inside");
        Fire(0,1,.8f,2,Vector2.zero);Check(ball.position.x>.5f,"outside");
        float previousFinish=float.PositiveInfinity;
        foreach(float offset in new[]{-.98f,-.7f,0f,.7f,.98f}){
            Fire(0,1,.8f,2,new Vector2(offset,0));
            Check(path[3].x<0 && speed.x>0 && ball.position.x>0,"outside arc");
            Check(omega.y>0,"right-foot spin");
            Check(ball.position.x<previousFinish,"outside spin response");
            previousFinish=ball.position.x;
            Debug.Log($"TRIVELA contact={offset:F2} first={path[3].x:F3} finish={ball.position.x:F3} spinY={omega.y:F2}");
        }
        foreach(float powerLevel in new[]{.45f,.7f,1f}){
            Fire(0,1.2f,powerLevel,2,Vector2.zero);
            Check(path[3].x<0 && speed.x>0 && ball.position.x>0,"power sweep");
        }
        foreach(float target in new[]{-2f,2f}){
            Fire(target,1,.8f,2,Vector2.zero);
            float line=target*(path[3].z-spot.z)/(GoalZ-spot.z);
            Check(path[3].x<line && ball.position.x>target,"angled trivela");
        }
        Fire(0,1,.8f,0,Vector2.right*.8f);Check(ball.position.x<-.3f,"right contact spins left");
        var taps=new[]{new Vector2(.5f,.42f),new Vector2(.2f,.42f),new Vector2(.8f,.42f),new Vector2(.45f,.1f),new Vector2(.54f,.9f)};
        for(int i=0;i<taps.Length;i++){
            var p=Strike.position+Vector2.Scale(Strike.size,taps[i]);
            ShotInput(2,p,true,false);Check(technique==i && bootFinger==2,"boot zone "+i);
            pressedAt-=FullCharge;ShotInput(2,p,false,true);
            Check(flying && Mathf.Abs(launchSpeed-TopSpeed(i))<.01f,"boot power "+i);
            Ready();
        }
        Check(BootHit(Strike.position)<0,"outside shoe");
        ShotInput(2,Strike.center,true,false);Check(!flying && bootFinger==2,"hold");
        pressedAt-=FullCharge*.5f;
        PoseStriker(-1);Capture("Build/Poster.png");
        PoseStriker(-1,true);Capture("Build/Windup.png");
        pressedAt=Time.unscaledTime-FullCharge*.5f;
        ShotInput(2,Strike.center,false,true);Check(flying && Mathf.Abs(strength-.5f)<.02f,"release");
        Ready();ShotInput(2,Strike.center,true,false);Release();ShotInput(2,Strike.center,false,true);
        Check(!flying,"cancel");
        ShotInput(1,Disc,true,false);Check(contact.magnitude<.01f,"center");
        keeperOn=true;SetShooting(true);Capture();
        for(int i=0;i<starts.Length;i++){
            ShotInput(1,Pin(i),true,false);
            Check(location==i,"location");
            var uv=cam.WorldToViewportPoint(new Vector3(aim.x,aim.y,GoalZ));
            var input=new Vector2(uv.x*W,(1-uv.y)*400);
            var expected=aim;
            aim=Vector2.zero;
            ShotInput(2,input,true,false);ShotInput(2,input,false,true);
            Check(Vector2.Distance(expected,aim)<.01f,"aim projection");
            Capture("Build/Angle"+i+".png");
            Fire(aim.x,aim.y,.90f,2,Vector2.zero);
            if(i==1)Check(outcome=="GOAL" && ball.position.x< -2,"far post curl");
            Debug.Log($"ANGLE {i} {outcome} {ball.position}");
            int score=goals,shots=attempts;
            AdvanceShot(.15f);AdvanceShot(.25f);AdvanceShot(.25f);
            var beforeReplay=Snapshot();
            BeginReplay();
            Check(replaying && ball.position==spot,"replay launch");
            KeeperReplayTests();
            PlayClip(.2f);Check(Mathf.Abs(cursor-.05f)<.001f,"quarter speed");
            var saved=clip[endFrame/2];
            Seek(saved.time);
            for(int j=0;j<3;j++){
                CameraAngle(j);
                Check(Vector3.Distance(ball.position,saved.position)<.001f,"unchanged replay frame");
                var replayUV=cam.WorldToViewportPoint(ball.position);
                Check(replayUV.z>0 && replayUV.x>0 && replayUV.x<1 && replayUV.y>0 && replayUV.y<1,"visible replay");
                if(i==1)Capture("Build/Replay"+j+".png");
            }
            ReplayInput(2,PauseTab.center,true,false);
            ReplayInput(2,Timeline.center,true,false);ReplayInput(2,Timeline.center,false,true);
            Check(paused && Mathf.Abs(cursor-Duration*.5f)<.001f,"paused scrub");
            Seek(Duration);Check(ball.position==beforeReplay.position,"replay end");
            Seek(0);ExitReplay();
            Check(!replaying && !cam.orthographic && ball.position==beforeReplay.position && attempts==shots && score==goals,"exit replay");
        }
        ShotInput(3,Pin(1),true,false);ShotInput(3,Pin(1),false,false);
        Check(location==1,"steady preset");
        ShotInput(5,MapZoom.center,true,false);
        Check(fullMap,"full pitch map");
        ShotInput(6,new Vector2(AngleMap.center.x+30*MapScale,AngleMap.y+14+84*MapScale),true,false);
        Check(Mathf.Abs(spot.x-30)<.01f && Mathf.Abs(spot.z-GoalZ+84)<.01f,"far spot");
        ShotInput(6,MapZoom.center,false,true);
        ShotInput(5,MapZoom.center,true,false);
        ShotInput(3,Pin(1),true,false);
        var free=new Vector2(AngleMap.center.x-13*MapScale,AngleMap.y+14+24*MapScale);
        ShotInput(3,free,false,false);ShotInput(3,free,false,true);
        Check(location==-1 && spot==new Vector3(-13,Radius,GoalZ-24),"free spot");
        float outside=Bend(2),inside=Bend(1),laces=TopSpeed(0);
        ShotInput(3,PlayerTab.center,true,false);
        Check(Bend(2)<outside && Bend(1)>inside && Spread(12)<Spread(24),"inside specialist");
        ShotInput(3,PlayerTab.center,true,false);
        Check(TopSpeed(0)>laces && Spread(24)<Spread(12),"power specialist");
        Check(players[0].gameObject.activeSelf && cam.WorldToViewportPoint(spot).y>0,"third person");
        KeeperIntegrationTests();
        DuelTests();
        FreeKickTests();
        SetShooting(false);Check(!shooting && !players[0].gameObject.activeSelf && players[1].gameObject.activeSelf,"3v3");
        Debug.Log("SHOT TESTS PASS");
    }
#endif
}
