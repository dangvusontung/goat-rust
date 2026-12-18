using System;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using UnityEngine;
using Newtonsoft.Json.Linq;
using Newtonsoft.Json;

public partial class VisionPitch {
#if UNITY_IOS && !UNITY_EDITOR
    const string CareerLibrary="__Internal",DrillLibrary="__Internal";
#else
    const string CareerLibrary="career",DrillLibrary="drill";
#endif
    [DllImport(CareerLibrary)] static extern IntPtr goat_command([MarshalAs(UnmanagedType.LPUTF8Str)]string input);
    [DllImport(CareerLibrary)] static extern void goat_free(IntPtr result);
    static JToken Call(string op,params object[] args){
        var data=new JObject{["op"]=op,["args"]=new JArray(args)};
        var ptr=goat_command(data.ToString(Formatting.None));
        try{
            var v=JToken.Parse(Marshal.PtrToStringUTF8(ptr));
            if(v is JObject obj && obj["bridgeError"]!=null)throw new Exception((string)obj["bridgeError"]);
            return v;
        }finally{goat_free(ptr);}
    }
    enum Page { Menu,Create,Club,Nation,Role,Home,Player,Train,Match,Table,Legacy,Country,Season,Retired,Trial,Pitch,Report,Game }
    Page page=Page.Menu;
    Rect MenuButton=>new Rect(shooting?110:270,15,64,37);
    string saveRoot;
    string SavePath=>Path.Combine(saveRoot??Application.persistentDataPath,"goat-career.sav");
    string HistoryPath=>Path.Combine(saveRoot??Application.persistentDataPath,"matches");
    JToken career,summary,clubs,nations,roles,beat,result,trial;
    string playerName="Minh",error="",notice="",filter="";
    int position,club,nation=-1,role=-1,intensity=1,seed=42;
    bool initialized,seasonClosed,confirmNew;
    readonly List<int> focus=new List<int>();
    readonly List<int> commands=new List<int>();
    readonly string[] positions={"Tiền đạo","Tiền đạo cánh","Tiền vệ biên","Hộ công","Tiền vệ trung tâm","Tiền vệ trụ","Hậu vệ biên","Trung vệ"};
    readonly string[] tabs={"Tổng quan","Cầu thủ","Tập luyện","Thi đấu","BXH","Di sản","Đội tuyển"};
    static bool Present(JToken token)=>token!=null && token.Type!=JTokenType.Null;
    void InitCareer(){
        if(initialized)return;
        if(!(bool)Call("init",Resources.Load<TextAsset>("beats").text))throw new Exception("Không đọc được dữ liệu trận đấu");
        initialized=true;
    }
    void Go(Page next){
        loadConfirm=false;page=next;scroll=Vector2.zero;filter="";error="";confirmNew=false;
        passingGesture=false;
        if(next==Page.Menu)openedAt=Time.unscaledTime;
        if(Event.current!=null)GUI.FocusControl(null);
    }
    static Striker CareerStriker(string name,JToken ratings){
        return new Striker(name,(int)ratings["finishing"],(int)ratings["longShots"],
            (int)ratings["shotPower"],(int)ratings["curve"],Specialty.Standard,
            (int)ratings["sprintSpeed"],(int)ratings["acceleration"],(int)ratings["agility"],
            (int)ratings["balance"],(int)ratings["closeControl"],(int)ratings["ballControl"]);
    }
    void Refresh(JToken next,bool save=true){
        if(!Present(next))throw new Exception("Không có dữ liệu sự nghiệp hợp lệ");
        career=next;
        summary=Call("summary");
        careerPlayer=CareerStriker((string)next["player_name"],summary["duel"]);
        intensity=(int)next["routine_intensity"];
        focus.Clear();
        int i=0;
        foreach(var a in summary["attrs"]){
            if(next["routine_focus_attr_names"].Any(n=>(string)n==(string)a["name"]))focus.Add(i);
            i++;
        }
        if(save && !(bool)Call("save",SavePath))throw new IOException("Không thể lưu sự nghiệp");
        if(save){File.Delete(RoundPath);saveMessage="";}
        if((bool)career["is_retired"])Go(Page.Retired);
    }
    void Resume(){
        InitCareer();
        if(!Present(career)){Refresh(Call("load",SavePath),false);RestoreBeat();}
        if(Present(beat)){Go(Page.Match);return;}
        Go((bool)career["is_retired"]?Page.Retired:seasonClosed?Page.Season:Page.Home);
    }
    void Create(){
        SetupCreation();
        InitCareer();
        clubs=Call("clubs",seed);nations=Call("nations");roles=Call("roles");
        Go(Page.Create);
    }
    void Begin(){
        if(string.IsNullOrWhiteSpace(playerName))throw new Exception("Nhập tên cầu thủ");
        var next=Call("new",playerName.Trim(),position,clubs[club]["club_id"],seed,
            role<0?null:roles[role]["role_id"],nation<0?null:nations[nation]);
        seasonClosed=false;result=beat=null;notice="";
        Refresh(next);Go(Page.Home);
    }
    void RunMatch(bool interactive){
        var v=Call(interactive?"match":"auto",career["round_ticket"]);
        if(!Present(v))throw new Exception("Không có trận đấu khả dụng");
        if(interactive){beat=v;result=null;notice="";choiceLog.Clear();beatInputs=new JArray();CheckpointBeat();}
        else {result=v[1];Refresh(v[0]);}
    }
    void PickBeat(int choice){
        var v=Call("pick",beat["beat_ticket"],choice);
        if(!Present(v))throw new Exception("Lượt này đã xử lý");
        RecordChoice(v,choice);
        beat=v["next_beat"];
        if(Present(beat)){beatInputs.Add(choice);CheckpointBeat();}
        if((bool)v["is_complete"]){result=v["final_result"];Refresh(v["game_state"]);beat=null;}
        scroll=Vector2.zero;
    }
    Vector2 scroll;
}
