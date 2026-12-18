using System;
using System.IO;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

public partial class VisionPitch {
    string ManualPath=>SavePath+".manual";
    string RoundPath=>SavePath+".match";
    JArray beatInputs=new JArray();
    void ManualSave(){
        if(Present(beat))throw new InvalidOperationException("Hãy kết thúc trận trước khi lưu tay.");
        if(!(bool)Call("save",ManualPath))throw new IOException("Không thể lưu tay");
        saveMessage="Đã lưu   ·   "+DateTime.Now.ToString("HH:mm");
    }
    void LoadManual(){
        Refresh(Call("load",ManualPath));
        result=beat=null;choiceLog.Clear();notice="";seasonClosed=false;
        Resume();
    }
    // The native slot is the state before kickoff. Only replay decisions for that slot.
    void CheckpointBeat(){
        var log=new JObject{
            ["base"]=Convert.ToBase64String(File.ReadAllBytes(SavePath)),
            ["inputs"]=beatInputs,
            ["signature"]=BeatSignature(beat)
        };
        File.WriteAllText(RoundPath+".tmp",log.ToString(Formatting.None));
        if(File.Exists(RoundPath))File.Replace(RoundPath+".tmp",RoundPath,null);
        else File.Move(RoundPath+".tmp",RoundPath);
    }
    static JToken BeatSignature(JToken at){
        var v=(JObject)at.DeepClone();v.Remove("beat_ticket");return v;
    }
    void RestoreBeat(){
        if(!File.Exists(RoundPath))return;
        try{
            var saved=JObject.Parse(File.ReadAllText(RoundPath));
            if((string)saved["base"]!=Convert.ToBase64String(File.ReadAllBytes(SavePath)))return;
            var inputs=(JArray)saved["inputs"];
            if(inputs.Count>255)throw new InvalidDataException();
            var restored=Call("match",career["round_ticket"]);
            choiceLog.Clear();
            foreach(int i in inputs){
                if(!Present(restored)||i<0||i>=((JArray)restored["choices"]).Count)throw new InvalidDataException();
                var outcome=Call("pick",restored["beat_ticket"],i);
                beat=restored;RecordChoice(outcome,i);restored=outcome["next_beat"];
            }
            if(!Present(restored)||!JToken.DeepEquals(BeatSignature(restored),saved["signature"]))throw new InvalidDataException();
            beatInputs=inputs;beat=restored;
        }catch(Exception){
            beat=null;choiceLog.Clear();
            Refresh(Call("load",SavePath),false);
            throw new InvalidDataException("Không thể khôi phục tình huống. Chọn tiếp tục để về trước trận.");
        }
    }
}
