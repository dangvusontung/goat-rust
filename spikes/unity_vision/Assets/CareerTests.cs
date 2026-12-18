#if UNITY_EDITOR
using System;
using System.IO;
using Newtonsoft.Json.Linq;
using UnityEngine;
public partial class VisionPitch {
    public void Cover(){
        SetShooting(true);SelectLocation(0);PoseStriker(-1);
        var b=players[0];
        var oldMask=cam.cullingMask;var oldSky=cam.backgroundColor;
        b.gameObject.layer=30;cam.cullingMask=1<<30;cam.backgroundColor=Hue("FF7654");
        var center=b.TransformPoint(new Vector3(0,1.433f,0));
        cam.transform.position=center+b.TransformDirection(new Vector3(-.59f,-.31f,1.16f));
        cam.transform.LookAt(center);cam.fieldOfView=40;
        Capture("Assets/Resources/Cover.png");
        b.gameObject.layer=0;cam.cullingMask=oldMask;cam.backgroundColor=oldSky;SelectLocation(1);
    }
    void CheckCareerDribble(){
        var save=File.ReadAllBytes(SavePath);
        career=summary=null;
        OpenDribble();
        var attrs=summary["attrs"];
        if(Current.name!=playerName || Current.finishing!=(int)attrs[2]["current"] ||
           Current.curve!=(int)attrs[21]["current"] ||
           Mathf.Abs(SprintSpeed-(5.9f+.012f*(int)attrs[1]["current"]))>.001f)
            throw new Exception("Career dribble ratings");
        Debug.Log($"RUST DUEL {Current.name} sprint {SprintSpeed:F2} finishing {Current.finishing} curve {Current.curve}");
        CheckCircles();
        var original=careerPlayer;
        float previousSpeed=0,previousSpread=float.MaxValue,previousBend=0;
        foreach(int rating in new[]{50,90}){
            var profile=(JObject)summary["duel"].DeepClone();
            foreach(var field in profile.Properties())field.Value=rating;
            careerPlayer=CareerStriker(playerName,profile);
            ResetDuel();
            DuelTouch(8,SprintPad,true,false);
            StepCarry(Vector2.up,1.5f);
            float pace=carryVelocity.magnitude;
            Debug.Log($"DUEL rating {rating} pace {pace:F2} spread {Spread(12):F4} bend {Bend(1):F2}");
            if(pace<=previousSpeed || Spread(12)>=previousSpread || Bend(1)<=previousBend)
                throw new Exception("Career dribble skill response");
            previousSpeed=pace;
            previousSpread=Spread(12);
            previousBend=Bend(1);
            CheckCircles();
        }
        careerPlayer=original;
        LeaveDuel();
        if(!System.Linq.Enumerable.SequenceEqual(save,File.ReadAllBytes(SavePath)))
            throw new Exception("Practice changed the career save");
    }
    public void CareerTests(){
        saveRoot=Directory.CreateDirectory(Path.Combine(Application.temporaryCachePath,Guid.NewGuid().ToString())).FullName;
        void Assert(bool ok,string label){if(!ok)throw new Exception("Career test: "+label);}
        try{
            foreach(var asset in new[]{"Entrance","GoatMark","Slant","Flags","tab_match","pos_ST"})Assert(Resources.Load<Texture2D>(asset),asset);
            Assert(TitleFont && BodyFont && StrongFace,"print typefaces");
            Create();playerName="Nguyễn Minh";Begin();
            Assert(summary["attrs"].HasValues && File.Exists(SavePath),"creation");
            CheckCareerDribble();
            ManualSave();Assert(File.Exists(ManualPath),"manual slot");LoadManual();
            Refresh(Call("train",new JArray(2,3,4),1));
            for(int i=0;i<12&&(bool)career["is_break_week"];i++)Refresh(Call("week"));
            RunMatch(true);
            PickBeat(0);
            if(Present(beat)){var original=BeatSignature(beat);career=beat=null;Resume();Assert(Present(beat)&&JToken.DeepEquals(original,BeatSignature(beat)),"restore in-progress beat");}
            for(int i=0;i<60&&Present(beat);i++)PickBeat(0);
            Assert(Present(result),"match result");
            career=null;Resume();
            Assert((string)career["player_name"]==playerName&&(int)career["season_round"]>0,"save reload");
            for(int i=0;i<80&&(int)career["season_round"]<(int)career["rounds_per_season"];i++){
                if((bool)career["is_break_week"])Refresh(Call("week"),false);
                else Refresh(Call("auto",career["round_ticket"])[0],false);
            }
            int old=(int)career["season_number"];
            Refresh(Call("end"));Refresh(Call("next"));
            Assert((int)career["season_number"]>old,"season rollover");
            TrialRun();Assert(Present(trial["title"]),"trial");
            OpenPitch(true);AdvancePitch("auto");Assert(tick>0,"training");
            OpenPitch(false);
            AdvancePitch(Present(batch["decision"])?batch["decision"]["options"][0]:null);int cursorTick=tick;ResumePitch();Assert(tick==cursorTick,"pitch resume");
            for(int i=0;i<1200&&!(bool)batch["finished"];i++){
                var d=batch["decision"];
                AdvancePitch(Present(d)?d["options"][0]:null);
            }
            Assert((bool)batch["finished"],"11v11");
            var saved=SendPitch("saveReport",true);
            report=saved;IndexReport();
            Debug.Log("REPORT "+saved["teams"].Type+" "+saved["teams"].First.Type);
            Reports();Assert(history.HasValues,"report history");
            Refresh(Call("retire"));Assert((bool)career["is_retired"],"retire");
            Debug.Log("CAREER TESTS PASS");
        }finally{Directory.Delete(saveRoot,true);saveRoot=null;}
    }
}
#endif
