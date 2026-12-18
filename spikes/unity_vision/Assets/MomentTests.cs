#if UNITY_EDITOR
using System;
using System.IO;
using UnityEngine;
using Newtonsoft.Json.Linq;

public partial class VisionPitch {
    // Script only the stick and the finger stroke. Scoring, interceptions and
    // tactical continuation use the same runtime calls as live play.
    void MomentDemoInput(int fixture,int variant){
        if(momentPhase!=MomentPhase.Control || takingRun || flying)return;
        int f=momentSteps/4;
        float side=fixture==1?-.24f:.34f;
        var direction=new Vector2(side,1);
        int fire=90;
        float corner=3;
        switch(variant){
            case 1:direction=Vector2.up;fire=-1;break;
            case 2:direction=new Vector2(fixture==1?.36f:-.48f,1);fire=-1;break;
            case 3:direction=new Vector2(fixture==1?.12f:-.25f,1);fire=-1;break;
            case 4:direction=new Vector2(.35f,1);fire=118;break;
            case 5:direction=f<40?new Vector2(.62f,1):f<78?new Vector2(-.94f,.6f):new Vector2(-.96f,1);fire=150;corner=-3;break;
            case 6:direction=f<30?new Vector2(-.5f,1):f<67?new Vector2(.9f,.7f):Vector2.up;fire=148;break;
            case 7:direction=f<36?new Vector2(.75f,1):f<73?new Vector2(-1,.5f):new Vector2(-.1f,1);fire=142;corner=2.8f;break;
            case 8:direction=Vector2.up;fire=68;corner=0;break;
            case 9:direction=Vector2.up;fire=48;corner=5.6f;break;
        }
        var stick=new Vector2(direction.x,-direction.y).normalized*46;
        MomentTouch(1,DuelStick+stick,f==0,false);
        if(f!=fire)return;
        var target=DuelScreen(new Vector3(0,Bar*.5f,GoalZ));
        var centre=target-DuelScreen(ball.position);
        float pixels=Mathf.Abs(DuelScreen(new Vector3(1,Bar*.5f,GoalZ)).x-target.x);
        float h=Mathf.Max(35,-centre.y);
        float length=h-7;
        var delta=new Vector2(centre.x*length/h+pixels*corner,-length);
        var touch=new Vector2(HudRight-150,285);
        MomentTouch(2,touch,true,false);
        flickStart=Time.unscaledTime-delta.magnitude/845;
        MomentTouch(2,touch+delta,false,true);
    }

    static void CheckMoment(bool condition,string label){
        if(!condition)throw new Exception("Moment failed: "+label);
    }

    void CheckTacticalGoal(){
        var original=momentDisplay;
        var opponentScores=(JObject)original.DeepClone();
        opponentScores["score"][1]=(int)original["score"][1]+1;
        ShowMomentFrame(opponentScores);
        CheckMoment(goalStampTime==GoalStampSeconds,"opponent goal");
        goalStampTime=0;
        ShowMomentFrame(opponentScores.DeepClone());
        CheckMoment(goalStampTime==0,"same score in next batch");
        ShowMomentFrame(original);
        CheckMoment(goalStampTime==0,"score correction");
    }

    void CheckKickoffPlayback(){
        // Second-half goal at 72:45. Follow the team markers across kickoff,
        // the 73:09 interval, and the next automatic decision batch.
        int liveFrames=0,at7309=0;
        bool restarted=false,received=false;
        float lastBallX=52.5f;
        var last=new Vector3[22];
        for(int i=0;i<240;i++){
            var previous=momentDisplay;
            for(int slot=0;slot<last.Length;slot++)last[slot]=tacticalBodies[slot].position;
            TickMoment(1f/60);
            if(!restarted){
                if((bool?)momentDisplay["reset"]==true)restarted=true;
                continue;
            }
            if(previous!=momentDisplay){
                CheckMoment((bool?)momentDisplay["reset"]!=true,"one kickoff reset");
                if(!received){
                    // Coral attacks toward increasing Rust X in this half.
                    float x=(float)momentDisplay["xy"][44];
                    CheckMoment(x<lastBallX,"kickoff pass travels back");
                    lastBallX=x;
                    if(Present(momentDisplay["owner"])){
                        CheckMoment((int)momentDisplay["owner"]==18 && x<44,"number 8 receives in own half");
                        received=true;
                    }
                }
            }
            float maxMove=0;
            for(int slot=0;slot<last.Length;slot++)
                maxMove=Mathf.Max(maxMove,Vector3.Distance(last[slot],tacticalBodies[slot].position));
            CheckMoment(maxMove>.0001f && maxMove<.3f,"tactical markers stalled or jumped after kickoff");
            liveFrames++;
            if(MomentSeconds()==73*60+9)at7309++;
        }
        CheckMoment(received,"midfielder collected kickoff");
        CheckMoment(liveFrames>=140 && at7309>=11,"73:09 covered");

        // The batch can contain up to 50 ticks, well beyond the short clip.
        var prior=batch;
        for(int i=0;i<610 && batch==prior;i++)TickMoment(1f/60);
        CheckMoment(batch!=prior && frame<0,"next batch available for interpolation");
        TickMoment(.1f);
        var tail=prior["frames"].Last["xy"];
        var head=batch["frames"][0]["xy"];
        for(int i=0;i<22;i++){
            Vector2 Read(JToken xy)=>new Vector2((float)xy[2*i],(float)xy[2*i+1]);
            var expected=Vector2.Lerp(Read(tail),Read(head),frame+1);
            var actual=TacticalPitch(tacticalBodies[i].position,momentDir);
            CheckMoment(Vector2.Distance(expected,actual)<.001f,"marker between batches");
        }
        Debug.Log($"KICKOFF PASS live={liveFrames} at73m09={at7309} acrossBatch=22");
    }

    void ReplayCheckpoint(int fixture){
        string digest=(string)batch["digest"];
        int end=tick;
        var score=batch["score"].DeepClone();
        ExitMoment();
        OpenMoment(fixture,true);
        CheckMoment(goalStampTime==0 && !goalStamp.enabled,"no goal stamp on resume");
        CheckMoment(tick==end && (string)batch["digest"]==digest && JToken.DeepEquals(batch["score"],score)
            && CommittedMomentCount==1 && PendingMoment==null,"resume after ACK");
        // Recreate a shutdown between durable result write and ACK commit.
        var list=(JArray)journal["commands"];
        var pending=(JObject)list.Last;
        pending.Remove();
        pending.Remove("digest");
        journal["pending"]=pending;
        SavePitch();
        ExitMoment();
        OpenMoment(fixture,true);
        CheckMoment(goalStampTime==0 && !goalStamp.enabled,"no goal stamp on resume");
        CheckMoment(tick==end && (string)batch["digest"]==digest && JToken.DeepEquals(batch["score"],score)
            && CommittedMomentCount==1 && PendingMoment==null,"resume prepared result");
        if(fixture==1)CheckKickoffPlayback();
        for(int i=0;i<1500 && momentPhase!=MomentPhase.FullTime;i++)TickMoment(.2f);
        CheckMoment(momentPhase==MomentPhase.FullTime && report!=null && !CanResumeMomentMatch,"full-time report");
        Debug.Log($"MOMENT RECOVERY PASS {fixture} digest={digest}");
    }

    void PlayMomentTest(int fixture,int variant,StreamWriter video,ref int picture){
        OpenMoment(fixture,false);
        momentBridgeTiming=true;
        bool recover=variant==5 && video==null;
        if(recover)CheckTacticalGoal();
        bool checkedOpen=false;
        int post=0;
        for(int i=0;i<1200;i++){
            var phase=momentPhase;
            var before=ball.position;
            MomentDemoInput(fixture,variant);
            TickMoment(1f/60);
            if(momentPhase==MomentPhase.Dive && phase==MomentPhase.Watch){
                var xy=momentDisplay["xy"];
                var anchor=TacticalWorld((float)xy[44],(float)xy[45],momentDir,.11f);
                CheckMoment(Vector3.Distance(anchor,ball.position)<.1f && ((fixture==1)==(momentDir==-1)),"entry");
                CheckMoment(tick==momentFixtureTick && controlled==9 && (int)PendingMoment["attacker"]==controlled,"identity");
                CheckMoment(tacticalBodies.Length==22 && ((JArray)PendingMoment["background"]).Count==19,"roster");
                if(recover && !checkedOpen){
                    var ticket=(string)PendingMoment["ticket"];
                    ExitMoment();
                    OpenMoment(fixture,true);
                    CheckMoment((string)PendingMoment["ticket"]==ticket && CommittedMomentCount==0,"resume before input");
                }
                checkedOpen=true;
            }
            if(phase==MomentPhase.Dive || phase==MomentPhase.Rise){
                var point=cam.WorldToViewportPoint(ball.position);
                CheckMoment(point.x>0 && point.x<1 && point.y>0 && point.y<1 && point.z>0,$"camera {fixture} {variant} {phase} {momentTime} {point} ball {ball.position}");
                if(phase==momentPhase)CheckMoment((before-ball.position).sqrMagnitude<.00001f,"stopped transition clock");
            }
            if(phase==MomentPhase.Control && momentPhase==MomentPhase.Result){
                CheckMoment((int)batch["clock240"]==momentStartClock+momentSteps,"clock");
                CheckMoment(tick==momentFixtureTick+(momentSteps+47)/48,"absolute tick");
                CheckMoment((int)batch["score"][0]==(momentResult=="goal"?1:0),"score");
                CheckMoment(CommittedMomentCount==1 && PendingMoment==null,"single resolution");
                PositionGoalStamp();
                CheckMoment(goalStamp.enabled==(momentResult=="goal"),"goal stamp on score change");
                var xy=batch["contactFrame"]["xy"];
                CheckMoment((TacticalPitch(ball.position,momentDir)-new Vector2((float)xy[44],(float)xy[45])).magnitude<.1f,"exit ball");
                if(momentResult=="tackle")CheckMoment((int)momentDisplay["owner"]==momentCB,"defending possession");
                if(momentResult=="keeper")CheckMoment((int)momentDisplay["owner"]==momentGK,"keeper possession");
                Debug.Log($"DEMO {fixture}/{variant} result={momentResult} steps={momentSteps} touches={dribbleTouches} shot={outcome}");
                if(variant==5)CheckMoment(momentResult==(fixture==2?"tackle":"goal"),"duel result");
                if(recover){ReplayCheckpoint(fixture);break;}
            }
            if(video!=null && i%2==0){
                var goals=momentDisplay["score"];
                video.WriteLine($"{picture}\t{fixture}\t{MomentSeconds()}\t{goals[0]}\t{goals[1]}\t{MomentLabel()}\t{momentPhase}");
                Capture($"Build/MomentFrames/{picture++:D5}.jpg");
            }
            if(momentResult!=null && momentPhase==MomentPhase.Watch && ++post>=(fixture==1?242:147))break;
        }
        CheckMoment(checkedOpen && (post>=147 || (recover && report!=null)),"round trip");
        if(!recover){
            PositionGoalStamp();
            CheckMoment(!goalStamp.enabled,"goal stamp cleared after return");
            CheckMoment(CommittedMomentCount==1 && tick>momentFixtureTick+(momentSteps+47)/48,"continued match");
        }
        ExitMoment();
        CheckMoment(!goalStamp.enabled,"goal stamp hidden on exit");
        CheckMoment(!duel && !tacticalActive && !momentMatch && Radius==DrillRadius,"cleanup");
    }

    public void LiveTapTests(){
        string previous=saveRoot;
        saveRoot=Path.Combine(Path.GetTempPath(),"goat-live-"+Guid.NewGuid());
        Directory.CreateDirectory(saveRoot);
        void Touch(Vector2 p,bool began=true){
            var pixel=new Vector2(p.x,400-p.y)*Scale;
            TouchPoint(12,pixel,0,began,false);
            TouchPoint(12,pixel,0,false,true);
        }
        Vector2 Ground(float x,float y)=>DuelScreen(TacticalWorld(x,y,tacticalDirection));
        try{
            File.WriteAllText(MomentResumeFile,"fixture");
            File.WriteAllText(ResumeFile,"standalone");
            OpenLiveTap(2);
            CheckMoment(liveTap && !momentFixture && tick==0 && turn==0,"fresh live friendly");
            bool first=false,second=false,pressed=false;
            for(int i=0;i<2000 && momentPhase==MomentPhase.Watch;i++){
                bool run=false,press=false;
                if(CanTapFrame(momentDisplay)){
                    int owner=(int?)momentDisplay["owner"]??-1;
                    if((tacticalDirection==1?!first:!second) && owner<11){
                        Touch(new Vector2(HudCenter,23));
                        Touch(Ground(-4,32));
                        Touch(Ground(60,32),false);
                        CheckMoment(pendingTap==null,"ignore HUD, stands and held finger");
                        Touch(Ground(58,25));
                        Touch(Ground(76.5f,19.25f));
                        // A centimetre on the tactical camera is well below one pixel.
                        CheckMoment(TapRole=="run" && Mathf.Abs((float)pendingTap["x"]-76.5f)<.01f &&
                            Mathf.Abs((float)pendingTap["y"]-19.25f)<.01f,
                            $"latest touch in pitch coordinates tick={tick} dir={tacticalDirection} owner={owner} p={Ground(76.5f,19.25f)} role={TapRole} tap={pendingTap} aspect={cam.aspect} W={W}");
                        run=true;
                    }else if(!pressed && owner>=11){
                        Touch(DuelScreen(tacticalBodies[owner].position));
                        CheckMoment(TapRole=="press" && JToken.DeepEquals(pendingTap["id"],liveDisplay["ownerId"]),
                            "press binds visible actor");
                        press=true;
                    }
                }else{
                    Touch(Ground(76,40));
                    CheckMoment(pendingTap==null,"ignore dead ball, restart and on-ball touch");
                }
                int before=tick;
                TickMoment(.2f);
                if((!run && !press) || (bool?)batch["tapAccepted"]!=true)continue;
                var accepted=journal["commands"].Last;
                CheckMoment((int)accepted["tick"]==before && (int)accepted["effectiveTick"]==before+1,
                    "command at cursor applies next tick");
                if(press)pressed=true;
                else if(!first){
                    first=true;
                    int savedTick=tick,savedTurn=turn;
                    var endpoint=batch["frames"].Last;
                    ExitMoment();
                    OpenLiveTap(0,true);
                    CheckMoment(tick==savedTick && turn==savedTurn && JToken.DeepEquals(momentDisplay,endpoint) &&
                        ((JArray)journal["commands"]).Count==1,"restore live cursor without duplicating tap");
                }else second=true;
            }
            CheckMoment(first && second && pressed,"off-ball controls in both halves");
            CheckMoment(momentPhase==MomentPhase.FullTime && (int)report["version"]==4 &&
                ((JArray)report["commands"]).Count==3,"full-time sparse report");
            CheckMoment(!File.Exists(LiveTapResumeFile) && File.ReadAllText(MomentResumeFile)=="fixture" &&
                File.ReadAllText(ResumeFile)=="standalone" && !File.Exists(SavePath),"isolated saves");
            ExitMoment();
            Debug.Log("LIVE TAP PASS run=2 press=1 restore=true");
        }finally{
            if(momentMatch)ExitMoment();
            Directory.Delete(saveRoot,true);
            saveRoot=previous;
        }
    }

    public void MomentTests(bool preview=false){
        bool record=preview && Environment.GetEnvironmentVariable("GOAT_MOMENT_VIDEO")=="1";
        string previous=saveRoot;
        saveRoot=Path.Combine(Path.GetTempPath(),"goat-moment-"+Guid.NewGuid());
        Directory.CreateDirectory(saveRoot);
        int picture=0;
        try{
            File.WriteAllText(ResumeFile,"standalone");
            if(record)Directory.CreateDirectory("Build/MomentFrames");
            using(var video=record?new StreamWriter("Build/MomentFrames/timeline.tsv"):null){
                foreach(int fixture in new[]{2,1}){
                    if(!preview || record)PlayMomentTest(fixture,5,video,ref picture);
                    else for(int variant=0;variant<10;variant++)PlayMomentTest(fixture,variant,null,ref picture);
                }
            }
            CheckMoment(File.ReadAllText(ResumeFile)=="standalone","independent journal");
            Debug.Log($"MOMENT PASS frames={picture}");
        }finally{Directory.Delete(saveRoot,true);saveRoot=previous;}
    }
}
#endif
