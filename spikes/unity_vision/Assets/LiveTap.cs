using System;
using System.IO;
using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    string LiveTapResumeFile=>Path.Combine(saveRoot??Application.persistentDataPath,"pitch-live-tap-v1.json");
    bool liveTap;
    int liveSeed,liveSavedTick;
    JObject pendingTap;
    int pendingTeam;
    float tappedAt;
    Vector3 tapGround;
    JToken liveDisplay=>momentDisplay?["tapState"];

    void OpenLiveTap(int matchSeed,bool resume=false){
        InitCareer();
        training=momentFixture=false;
        PendingMoment=pendingTap=journal=null;
        CommittedMomentCount=0;
        tappedAt=-1;
        var saved=resume?JObject.Parse(File.ReadAllText(LiveTapResumeFile)):null;
        liveSeed=resume?(int)saved["config"]["seed"]:matchSeed;
        // This friendly always uses the built-in squads. Never replay a savePath
        // or fixture option from a file into the active Career.
        var config=FriendlyMomentConfig(liveSeed);
        config["liveTap"]=true;
        if(resume)config["resumeMatchId"]=saved["config"]["resumeMatchId"];
        StartBatch(config);
        if(batch["frames"][0]["tapState"] is not JObject || (int?)batch["endTick"]!=0)
            throw new InvalidDataException("Cần bản mô phỏng hỗ trợ chạm sân");
        if(!resume){
            config["resumeMatchId"]=Call("pitch",new JObject{["id"]=session,["sync"]=true})["matchId"];
            saved=new JObject{["config"]=config,["commands"]=new JArray(),["tick"]=0};
            WritePitchJournal(LiveTapResumeFile,saved);
        }else if((int)saved["tick"]>0){
            var restore=new JObject{["tick"]=saved["tick"],["commands"]=saved["commands"]};
            batch=Dispatch(new JObject{["restoreLive"]=restore});
            turn=(int)batch["turn"];
            tick=(int)batch["endTick"];
            frame=((JArray)batch["frames"]).Count-1;
        }
        journal=saved;
        liveSavedTick=tick;
        EnterMoment();
    }

    void PauseLiveTap(){
        pendingTap=null;
        if(journal==null || liveSavedTick==tick)return;
        // A storage error must not prevent the player from leaving the pitch.
        try{SavePitch();liveSavedTick=tick;}
        catch(IOException e){Debug.LogException(e);}
        catch(UnauthorizedAccessException e){Debug.LogException(e);}
    }

    bool CanTapFrame(JToken sample)=>
        sample?["tapState"] is JObject && (int?)sample["dead"]==0 &&
        (bool?)sample["goal"]!=true && (bool?)sample["reset"]!=true &&
        (int?)sample["owner"]!=controlled &&
        (((int?)sample["dismissedMask"]??0)&(1<<controlled))==0;

    void AdvanceLiveTap(){
        // The picture just reached N+1. Submit only the latest tap made while
        // viewing N -> N+1. Never retarget a press if the ball has moved on.
        var cmd=new JObject{["continue"]=true};
        if(pendingTap!=null && CanTapFrame(momentDisplay) && pendingTeam==(int?)liveDisplay["team"] &&
           (pendingTap["id"]==null || JToken.DeepEquals(pendingTap["id"],liveDisplay["ownerId"])))
            cmd["tap"]=pendingTap;
        pendingTap=null;
        RunPitch(cmd,false);
        if(batch["acceptedTap"] is JObject accepted)
            ((JArray)journal["commands"]).Add(accepted);
        journal["tick"]=tick;
        // Journal only Rust-confirmed taps. Bound progress lost to a hard kill
        // while keeping durable writes out of the 5 Hz simulation loop.
        if(tick-liveSavedTick>=25){SavePitch();liveSavedTick=tick;}
    }

    void QueueLiveTap(Vector2 p){
        if(momentPhase!=MomentPhase.Watch || tacticalView!="tactical" ||
           !CanTapFrame(momentDisplay) || p.y<46 || p.x<0 || p.x>W || p.y>400)return;
        var ray=cam.ViewportPointToRay(new Vector3(p.x/W,1-p.y/400,0));
        var plane=new Plane(Vector3.up,0);
        if(!plane.Raycast(ray,out float distance))return;
        var point=TacticalPitch(ray.GetPoint(distance),tacticalDirection);
        if(point.x<0 || point.x>PitchLength || point.y<0 || point.y>2*PitchSide)return;
        int holder=(int?)momentDisplay["owner"]??-1;
        bool press=holder>=0 && holder/11!=controlled/11 && Present(liveDisplay["ownerId"]) &&
            Vector2.Distance(p,DuelScreen(tacticalBodies[holder].position))<=13;
        pendingTap=press
            ?new JObject{["type"]="press",["id"]=liveDisplay["ownerId"]}
            :new JObject{["type"]="runTo",["x"]=point.x,["y"]=point.y};
        pendingTeam=(int)liveDisplay["team"];
        tapGround=ray.GetPoint(distance)+Vector3.up*.10f;
        tappedAt=momentTime;
    }

    // During the first interpolation after dispatch the visible player sample
    // still carries the previous order. Preview the confirmed role right away.
    JToken TapFeedback=>frame<0 && (bool?)batch["tapAccepted"]==true
        ?batch["frames"][0]["tapState"]:liveDisplay;
    string TapRole=>pendingTap!=null?(pendingTap["id"]==null?"run":"press"):(string)TapFeedback?["status"];
}
