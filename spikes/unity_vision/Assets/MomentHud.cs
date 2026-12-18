using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    const float GoalStampSeconds=1.35f;
    float goalStampTime;
    SpriteRenderer goalStamp;

    void PrepareGoalStamp(){
        if(goalStamp)return;
        var texture=Resources.Load<Texture2D>("Goal");
        goalStamp=Group("GOAL!",cam.transform,Vector3.zero).gameObject.AddComponent<SpriteRenderer>();
        goalStamp.sprite=Sprite.Create(texture,new Rect(0,0,texture.width,texture.height),
            new Vector2(.5f,.5f),texture.height,0,SpriteMeshType.FullRect);
        goalStamp.enabled=false;
    }

    // Both the 3D handoff and the tactical view consume the confirmed score.
    // The first frame of a reopened match is a baseline, even after a goal.
    void ShowMomentFrame(JToken next){
        if(momentDisplay==next)return;
        var before=momentDisplay?["score"];
        var score=next["score"];
        if(before!=null && ((int)score[0]>(int)before[0] || (int)score[1]>(int)before[1]))
            goalStampTime=GoalStampSeconds;
        momentDisplay=next;
    }

    // Anchor to the camera so the phone and Editor captures see the same print.
    void PositionGoalStamp(){
        goalStamp.enabled=goalStampTime>0;
        if(!goalStamp.enabled)return;
        float age=GoalStampSeconds-goalStampTime;
        float pop=.58f+.51f*Ease(age/.13f)-.09f*Ease((age-.13f)/.12f);
        float fade=Ease(goalStampTime/.24f);
        float depth=cam.nearClipPlane+.1f;
        float height=2*depth*Mathf.Tan(cam.fieldOfView*.5f*Mathf.Deg2Rad);
        goalStamp.transform.localPosition=new Vector3(0,height*(.274f+.035f*(1-fade)),depth);
        goalStamp.transform.localScale=Vector3.one*(height*.176f*pop);
        goalStamp.color=new Color(1,1,1,fade);
    }

    Rect MomentExit=>new Rect(HudLeft,14,66,30);
    Rect MomentAgain=>new Rect(HudCenter-80,310,160,42);
    void MomentTouch(int id,Vector2 p,bool down,bool up){
        if(down && MomentExit.Contains(p)){ExitMoment();return;}
        if(down && momentPhase==MomentPhase.FullTime && MomentAgain.Contains(p)){
            int next=momentDir==1?1:2;
            bool live=liveTap;
            ExitMoment();
            try{if(live)OpenLiveTap(liveSeed+1);else OpenMoment(next,false);}
            catch(System.Exception e){error=e.Message;Debug.LogException(e);}
            return;
        }
        if(liveTap && down && momentPhase==MomentPhase.Watch)QueueLiveTap(p);
        if(momentPhase==MomentPhase.Control && !takingRun && !flying)FlickInput(id,p,down,up);
    }
    int MomentSeconds(){
        var time=momentDisplay["clock"];
        int half=(int)time[0];
        int seconds=momentPhase==MomentPhase.Watch || momentPhase==MomentPhase.FullTime
            ?(int)time[1]/5:(momentStartClock+momentSteps)/240;
        return (half-1)*2700+seconds;
    }
    string MomentLabel(){
        switch(momentPhase){
            case MomentPhase.Dive:return "SỐ 10 NHẬN BÓNG";
            case MomentPhase.FullTime:return "HẾT GIỜ";
            case MomentPhase.Result:
            case MomentPhase.Rise:
                return momentResult switch {
                    "goal"=>"GOAL!", "keeper"=>"THỦ MÔN CẢN PHÁ", "tackle"=>"TRUNG VỆ CẮT BÓNG",
                    "out"=>"RA NGOÀI", "shoot"=>"DỨT ĐIỂM", "loose"=>"BÓNG BẬT RA",_=>"TIẾP TỤC"
                };
            case MomentPhase.Control:return flying || takingRun?"DỨT ĐIỂM":"RÊ & SÚT";
            default:return "GIAO HỮU";
        }
    }
    void MomentHud(){
        Tag(MomentExit,"‹ MENU",false,12);
        var score=momentDisplay["score"];
        int s=MomentSeconds();
        var board=new Rect(HudCenter-124,14,248,29);
        HudPaper(board,HudInk);
        var timer=new Rect(board.x,board.y,64,29);
        HudPaper(timer,HudGold);
        HudType(timer,$"{s/60:00}:{s%60:00}",HudInk,15);
        HudType(new Rect(timer.xMax,board.y,184,29),$"LAM    {score[0]}  –  {score[1]}    ĐỎ",HudCream,15);
        if(liveTap && momentPhase==MomentPhase.Watch){
            string role=TapRole;
            bool rival=(int?)momentDisplay["owner"]>=11;
            string hint=role switch {
                "run"=>"CHẠY CHỖ", "press"=>"ÁP SÁT", "cover"=>"BỌC LÓT",
                _ when !CanTapFrame(momentDisplay)=>"",
                _=>rival?"CHẠM ĐỂ ÉP":"CHẠM CỎ ĐỂ CHẠY"
            };
            float width=Mathf.Min(142,HudRight-board.xMax-6);
            if(width>78 && hint!=""){
                var tag=new Rect(HudRight-width,14,width,29);
                HudPaper(tag,HudInk);
                HudType(tag,hint,role=="cover"?HudMint:HudGold,width>118?12:9);
            }
        }
        if(momentPhase==MomentPhase.Watch ||
           (momentResult=="goal" && (momentPhase==MomentPhase.Result || momentPhase==MomentPhase.Rise)))return;
        var notice=new Rect(HudCenter-101,43,202,22);
        HudPaper(notice,HudInk);
        if(momentPhase==MomentPhase.Control && !takingRun && !flying){
            HudType(notice,"Đổi hướng  ·  Vuốt lên để sút",HudCream,12);
            Fill(new Rect(notice.x,notice.yMax,notice.width*(1-momentSteps/1440f),3),HudGold);
            DrawFlick();
        }else HudType(notice,MomentLabel(),HudGold,13);
        if(momentPhase==MomentPhase.FullTime)Tag(MomentAgain,liveTap?"TRẬN KHÁC":"PHA KHÁC",true);
    }
}
