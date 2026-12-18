#if UNITY_EDITOR
using System;
using System.IO;
using UnityEngine;
using Newtonsoft.Json.Linq;

public partial class VisionPitch {
    // Only inject a down/up pair in screen pixels. Both the command and
    // the target marker go through the same path as a touch on the phone.
    void TapOnPitch(Vector3 point){
        var uv=cam.WorldToViewportPoint(point);
        CheckMoment(uv.z>0 && uv.x>0 && uv.x<1 && uv.y>0 && uv.y<1,"tap in view");
        var finger=new Vector2(uv.x*Screen.width,uv.y*Screen.height);
        TouchPoint(0,finger,0,true,false);
        TouchPoint(0,finger,0,false,true);
    }

    public void RecordLiveTaps(){
        const string folder="Build/LiveTapFrames";
        Directory.CreateDirectory(folder);
        string previous=saveRoot;
        saveRoot=Path.Combine(Path.GetTempPath(),"goat-tap-preview-"+Guid.NewGuid());
        Directory.CreateDirectory(saveRoot);
        try{
            using var log=new StreamWriter(folder+"/timeline.tsv");
            const int seed=322,runAt=62,pressAt=506;
            void StartRun()=>TapOnPitch(TacticalWorld(72,20,tacticalDirection));
            // One continuous passage. Only the three finger events are scripted.
            OpenLiveTap(seed);
            // The pitch reuses its animated meshes between friendlies. Align
            // their cosmetic phases as well as the simulation in the replay.
            var stride=(float[])tacticalPhases.Clone();
            var spin=ball.rotation;
            int picture=0,runFrames=0,pressFrames=0,carrier=-1;
            float startGap=0,nearest=float.PositiveInfinity;
            bool released=false;
            JToken beforePress=null;
            for(int i=0;i<16*60;i++){
                if(i==runAt)StartRun();
                if(i==pressAt){
                    beforePress=momentDisplay.DeepClone();
                    carrier=(int?)momentDisplay["owner"]??-1;
                    CheckMoment(carrier>=11,"opponent controls ball at tap");
                    startGap=Vector3.Distance(tacticalBodies[controlled].position,tacticalBodies[carrier].position);
                    TapOnPitch(tacticalBodies[carrier].position);
                }
                if(i==758)TapOnPitch(TacticalWorld(50,30,tacticalDirection));
                TickMoment(1f/60);
                var status=(string)liveDisplay?["status"];
                if(status=="run")runFrames++;
                if(status=="press"){
                    CheckMoment(carrier==(int?)momentDisplay["owner"],"press follows the selected player");
                    pressFrames++;
                    nearest=Mathf.Min(nearest,Vector3.Distance(tacticalBodies[controlled].position,tacticalBodies[carrier].position));
                }
                if(pressFrames>0 && status=="cancelled")released=true;
                if(i%2!=0)continue;
                var goals=momentDisplay["score"];
                string action=i<418?"CHẠY CHỖ":i<738?"PRESSING":"PHẢN CÔNG";
                log.WriteLine($"{picture}\t{action}\t{MomentSeconds()}\t{goals[0]}\t{goals[1]}\t{status}\t{tick}\t{i}");
                Capture($"{folder}/{picture++:D5}.jpg");
            }
            Debug.Log($"LIVE TAP CLIP run={runFrames} press={pressFrames} start={startGap:F2} nearest={nearest:F2} released={released}");
            CheckMoment(runFrames>=60 && pressFrames>=60 && nearest<startGap-6 && released &&
                ((JArray)journal["commands"]).Count==3,"live tap clip");
            ExitMoment();

            // Comparison covers 7.2–12.2s. Seek by playing the same match up
            // to the press and leave the second input to the AI this time.
            Directory.CreateDirectory(folder+"/auto");
            OpenLiveTap(seed);
            stride.CopyTo(tacticalPhases,0);
            ball.rotation=spin;
            for(int i=0;i<732;i++){
                if(i==runAt)StartRun();
                if(i==pressAt)CheckMoment(JToken.DeepEquals(beforePress,momentDisplay),"identical lead-in");
                TickMoment(1f/60);
                if(i>=432 && i%2==0)Capture($"{folder}/auto/{i/2:D5}.jpg");
            }
            CheckMoment(((JArray)journal["commands"]).Count==1,"no second tap in comparison");
            Debug.Log($"LIVE TAP PREVIEW PASS frames={picture}");
        }finally{
            if(momentMatch)ExitMoment();
            Directory.Delete(saveRoot,true);
            saveRoot=previous;
        }
    }
}
#endif
