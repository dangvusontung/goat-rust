using System;
using System.IO;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    string MomentResumeFile=>Path.Combine(saveRoot??Application.persistentDataPath,"pitch-moment-v1.json");
    bool CanResumeMomentMatch=>File.Exists(MomentResumeFile);
    bool momentFixture;
    int momentFixtureTick;
    JObject PendingMoment;
    int CommittedMomentCount;
    bool momentBridgeTiming;

    void LogMomentBridge(string operation,double began,double ffi,double journalMs,int gc){
        double now=Time.realtimeSinceStartupAsDouble;
        Debug.Log($"GOAT MomentBridge {operation} t={now:F3}s tick={tick} totalMs={(now-began)*1000:F2} ffiMs={ffi:F2} journalMs={journalMs:F2} gc0={GC.CollectionCount(0)-gc}");
    }

    static JObject FriendlyMomentConfig(int matchSeed)=>new JObject{
        ["seed"]=matchSeed,["mobileRules"]=true,["kickoffBackPass"]=true,
        ["training"]=false,["shortClock"]=true,["role"]="forward",
        ["scenario"]="career",["engineVersion"]=2,["guarded"]=true,
        ["portableMath"]=true,["defaultRoster"]=true
    };

    void StartMomentMatch(int fixtureSeed,bool resume){
        if(!resume&&fixtureSeed!=1&&fixtureSeed!=2)throw new ArgumentOutOfRangeException(nameof(fixtureSeed));
        training=false;
        momentFixture=true;
        momentBridgeTiming=PlayerPrefs.GetInt("goat.moment.bridgeTiming",0)==1;
        CommittedMomentCount=0;
        PendingMoment=null;
        journal=null;
        if(!resume){
            var config=FriendlyMomentConfig(fixtureSeed);
            config["momentFixture"]=true;
            momentFixtureTick=fixtureSeed==1?755:377;
            StartBatch(config);
            config["resumeMatchId"]=Call("pitch",new JObject{["id"]=session,["sync"]=true})["matchId"];
            var created=new JObject{["config"]=config,["commands"]=new JArray()};
            WritePitchJournal(MomentResumeFile,created);
            journal=created;
            return;
        }

        var saved=JObject.Parse(File.ReadAllText(MomentResumeFile));
        var req=(JObject)saved["config"];
        momentFixtureTick=(int)req["seed"]==1?755:377;
        StartBatch(req);
        foreach(JObject cmd in saved["commands"]){
            if(cmd["resolveMoment"]==null){
                RunPitch(cmd,false);
                continue;
            }
            ReplayMomentOpen((string)cmd["ticket"]);
            var ack=(JObject)Dispatch(RequestMoment(cmd));
            if(!JToken.DeepEquals(cmd["digest"],ack["digest"]))
                throw new InvalidDataException("Moment journal checkpoint mismatch");
            ApplyMomentAck(ack);
        }
        journal=saved;
        frame=batch["frames"].Count()-1;
        if(saved["pending"] is JObject pending){
            ReplayMomentOpen((string)pending["ticket"]);
            if(pending["resolveMoment"] is JObject result)ResolveMoment(result);
        }
    }

    void ReplayMomentOpen(string ticket){
        var payload=SendPitch("beginMoment",true) as JObject;
        if(payload==null||(string)payload["ticket"]!=ticket)
            throw new InvalidDataException("Moment journal ticket mismatch");
        PendingMoment=payload;
    }

    JObject BeginMoment(){
        if(!momentFixture||journal==null)return null;
        if(PendingMoment!=null)return (JObject)PendingMoment.DeepClone();
        if(tick!=momentFixtureTick||CommittedMomentCount>0||frame<batch["frames"].Count()-1)return null;
        double began=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        int gc=momentBridgeTiming?GC.CollectionCount(0):0;
        if(!(SendPitch("beginMoment",true) is JObject payload))return null;
        double afterFfi=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        var next=(JObject)journal.DeepClone();
        next["pending"]=new JObject{["ticket"]=payload["ticket"]};
        double beforeWrite=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        WritePitchJournal(MomentResumeFile,next);
        double journalMs=momentBridgeTiming?(Time.realtimeSinceStartupAsDouble-beforeWrite)*1000:0;
        journal=next;
        PendingMoment=payload;
        var result=(JObject)payload.DeepClone();
        if(momentBridgeTiming)LogMomentBridge("begin",began,(afterFfi-began)*1000,journalMs,gc);
        return result;
    }

    static JObject RequestMoment(JObject cmd)=>new JObject{
        ["ticket"]=cmd["ticket"],["resolveMoment"]=cmd["resolveMoment"]
    };

    JObject ResolveMoment(JObject result){
        if(PendingMoment==null||journal==null)throw new InvalidOperationException("No pending moment");
        double began=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        int gc=momentBridgeTiming?GC.CollectionCount(0):0;
        double journalMs=0;
        var req=(JObject)journal["pending"];
        if(req["resolveMoment"]==null){
            var prepared=(JObject)journal.DeepClone();
            prepared["pending"]["resolveMoment"]=result.DeepClone();
            double beforePrepare=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
            WritePitchJournal(MomentResumeFile,prepared);
            if(momentBridgeTiming)journalMs=(Time.realtimeSinceStartupAsDouble-beforePrepare)*1000;
            journal=prepared;
            req=(JObject)prepared["pending"];
        }else if(!JToken.DeepEquals(req["resolveMoment"],result)){
            throw new InvalidOperationException("Moment result differs from the journal");
        }
        double beforeFfi=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        var ack=(JObject)Dispatch(RequestMoment(req));
        double ffiMs=momentBridgeTiming?(Time.realtimeSinceStartupAsDouble-beforeFfi)*1000:0;
        var committed=(JObject)journal.DeepClone();
        var command=(JObject)committed["pending"];
        command["digest"]=ack["digest"];
        ((JArray)committed["commands"]).Add(command.DeepClone());
        committed.Remove("pending");
        double beforeCommit=momentBridgeTiming?Time.realtimeSinceStartupAsDouble:0;
        WritePitchJournal(MomentResumeFile,committed);
        if(momentBridgeTiming)journalMs+=(Time.realtimeSinceStartupAsDouble-beforeCommit)*1000;
        journal=committed;
        ApplyMomentAck(ack);
        if(momentBridgeTiming)LogMomentBridge("resolve",began,ffiMs,journalMs,gc);
        return ack;
    }

    void ApplyMomentAck(JObject ack){
        previousBatch=batch;
        previousRoster=roster.DeepClone();
        previousRatings=ratings.DeepClone();
        batch=ack;
        tick=(int)ack["endTick"];
        turn=(int)ack["turn"];
        frame=0;
        pointOptions=reserves=null;
        CommittedMomentCount++;
        PendingMoment=null;
    }
}
