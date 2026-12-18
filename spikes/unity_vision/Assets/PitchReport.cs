using System;
using System.Linq;
using System.Collections.Generic;
using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    int reportTab;
    JToken indexedReport;
    string verification="";
    readonly List<(int order,string label,bool highlight)> momentsLog=new List<(int,string,bool)>();
    void Reports(){
        history=Call("pitch",new JObject{["historyDir"]=HistoryPath,["listReports"]=true});
        report=batch=null;Go(Page.Report);
    }
    void IndexReport(){
        verification="";momentsLog.Clear();
        var names=report["names"];int half=(int)report["firstHalfTicks"];
        string Player(JToken id)=>Present(id)?(string)names[(int)id]:"";
        void Add(int order,int k,string title,string who,bool highlight){
            int start=k<half||title=="Nghỉ giữa hiệp"?0:half;
            int live=k-start;
            foreach(var span in report["deadSpans"]??new JArray())
                live-=Math.Max(0,Math.Min(k,(int)span[1])-Math.Max(start+1,(int)span[0])+1);
            int scale=(int?)report["clockScale"]??1;
            int min=live*scale/300;
            if((int?)report["version"]==3){
                int elapsed=live*scale*48;
                foreach(var span in report["momentSpans"]??new JArray()){
                    int first=(int)span[0],last=(int)span[1],steps=(int)span[2];
                    int from=Math.Max(start+1,first),to=Math.Min(k,last);
                    if(from>to)continue;
                    int liveRows=to-from+1;
                    foreach(var dead in report["deadSpans"]??new JArray())
                        liveRows-=Math.Max(0,Math.Min(to,(int)dead[1])-Math.Max(from,(int)dead[0])+1);
                    elapsed-=liveRows*scale*48;
                    elapsed+=Math.Min(steps,(to-first+1)*48)-Math.Min(steps,(from-first)*48);
                }
                min=Mathf.Clamp(elapsed,0,648000)/14400;
            }
            int offset=start==0?0:45;
            string stamp=min<=45?$"{min+offset}′":$"{45+offset}+{min-45}′";
            momentsLog.Add((order,$"{stamp}    {title}   {who}",highlight));
        }
        var deliveries=new Dictionary<int,string>();
        foreach(var d in report["details"]?["deliveries"]??new JArray())deliveries[(int)d[0]]=(string)d[1];
        var teams=new Dictionary<int,int>();for(int i=0;i<22;i++)teams[i]=i/11;
        int[] score={0,0};
        var assists=new Dictionary<int,string>();
        JToken prev=null;
        string Kind(JToken a)=>a["incident"] is JObject o?o.Properties().First().Name:(string)a["incident"];
        var records=report["actions"].Where(a=>Kind(a)!="possession").ToList();
        foreach(var a in records){
            var kind=Kind(a);
            if(kind=="substitution")teams[(int)a["incident"][kind]["incoming"]]=(int)a["team"];
            if(kind=="passCompleted")prev=a;
            else if(kind=="shotTaken"){
                if(prev!=null&&(int?)prev["team"]==(int?)a["team"]&&(int?)prev["controller"]==(int?)a["actor"]&&(int?)prev["actor"]!=(int?)a["actor"])
                    assists[(int)a["action"]]=Player(prev["actor"]);
                prev=null;
            }else if(new[]{"passPlayed","actionEnded","heavyTouch","tackleWon","interception","foulConfirmed","offsideOffence","cornerAwarded","kickOff","halfTime"}.Contains(kind))prev=null;
        }
        foreach(var group in records.GroupBy(a=>(int)a["action"]==0||Kind(a)=="penaltyAwarded"||Kind(a)=="restartRetaken"?-1-(int)a["order"]:(int)a["action"])){
            var first=group.First();var last=group.Last();var at=last;
            var kinds=new HashSet<string>(group.Select(Kind));bool Has(string k)=>kinds.Contains(k);
            bool hot=true;string title,who=Player(first["actor"]);
            if(Has("goalOverturned"))title="Hủy bàn · Việt vị";
            else if(Has("goalAwarded")){
                at=group.First(a=>Kind(a)=="goalAwarded");int side=(int)at["team"];score[side]++;
                bool own=Present(at["actor"])&&teams.TryGetValue((int)at["actor"],out int team)&&team!=side;
                title=(own?"Phản lưới":Has("penaltyKick")?"Ghi bàn 11 m":"Vào")+"   "+score[0]+"–"+score[1];
                who=Player(at["actor"]);
                if(!own&&assists.TryGetValue((int)at["action"],out string pass))who+=" · Kiến tạo "+pass;
            }else if(Has("dismissal"))title=Has("caution")?"Thẻ vàng thứ hai":"Thẻ đỏ";
            else if(Has("caution"))title="Thẻ vàng";
            else if(Has("shotTaken")){
                title=Has("shotCancelled")?"Hủy cú sút":Has("keeperClaim")?"Bắt gọn":Has("keeperParry")?"Đẩy bóng":Has("block")?(Has("shotOnTarget")?"Phá bóng trên vạch":"Chặn cú sút"):Has("woodwork")?"Chạm khung gỗ":Has("shotOnTarget")?"Sút trúng đích":"Sút chệch";
                if(Has("penaltyKick"))title="11 m · "+title;
            }else if(Has("penaltyAwarded"))title="Phạt đền";
            else if(Kind(first)=="substitution"){
                var sub=first["incident"]["substitution"];title="Thay người";who=Player(sub["outgoing"])+" → "+Player(sub["incoming"]);
            }else if(Has("kickOff"))title=(int)first["tick"]==half?"Bắt đầu hiệp hai":"Giao bóng";
            else if(Has("halfTime"))title="Nghỉ giữa hiệp";
            else if(Has("fullTime"))title="Hết trận";
            else{
                hot=false;
                if(Has("passPlayed")){
                    deliveries.TryGetValue((int)first["action"],out string style);
                    title=(style switch{"cross"=>"Tạt bóng","lofted"=>"Chuyền bổng","curved"=>"Chuyền xoáy","through"=>"Chọc khe",_=>"Chuyền"})+
                        (Has("passCompleted")?" thành công":Has("interception")?" bị cắt":" hỏng");
                    if(first["execution"] is JObject e&&Present(e["receiver"]))who+=" → "+Player(e["receiver"]);
                }else if(Has("carryStarted")&&Kind(last)=="carryEnded")title=$"Dẫn bóng {(float)last["incident"]["carryEnded"]["centimetres"]/100:0.0} m";
                else title=kinds.Select(k=>k switch{
                    "takeOnWon"=>"Qua người","takeOnLost"=>"Mất bóng","feintFailed"=>"Đảo chân hỏng","feintSucceeded"=>"Đảo chân thành công",
                    "cornerAwarded"=>"Phạt góc","foulConfirmed"=>"Phạm lỗi","offsideOffence"=>"Việt vị","tackleWon"=>"Tắc bóng",
                    "heavyTouch"=>"Đỡ bóng lỗi","restartRetaken"=>"Thực hiện lại","advantagePlayed"=>"Lợi thế",
                    "advantageRecalled"=>"Thu hồi lợi thế","advantageRealised"=>"Tận dụng lợi thế","interception"=>"Cắt bóng",_=>null
                }).FirstOrDefault(v=>v!=null);
                if(title==null)continue;
                if(Present(last["controller"]))who+=" · Giữ bóng "+Player(last["controller"]);
            }
            Add((int)at["order"],(int)at["tick"],title,who,hot);
        }
        foreach(var award in report["details"]?["restarts"]??new JArray()){
            string title=((string)award["kind"]) switch{"GoalKick"=>"Phát bóng","Throw"=>"Ném biên","Free"=>"Phạt trực tiếp","Indirect"=>"Phạt gián tiếp","DropBall"=>"Thả bóng",_=>null};
            if(title!=null)Add((int)award["id"],(int)award["tick"],title,Player(award["taker"]),false);
        }
        momentsLog.Sort((a,b)=>a.order.CompareTo(b.order));
        indexedReport=report;
    }
    void DrawReports(){
        if(report==null){
            Section("11 V 11","Lịch sử trận đấu");
            if(!history.HasValues)Info("Chưa có trận đã lưu");
            int n=history.Count();
            foreach(var id in history){
                if(ActionRow($"TRẬN {n--:00}    /    {id}")){
                    report=Call("pitch",new JObject{["historyDir"]=HistoryPath,["loadReport"]=id});
                    reportTab=0;scroll.y=0;return;
                }
            }return;
        }
        var teams=report["teams"];
        Section("BÁO CÁO TRẬN ĐẤU",$"XANH   {teams[0]["goals"]}   –   {teams[1]["goals"]}   ĐỎ");
        var tab=Row();tab.width=(tab.width-8)/3;
        for(int i=0;i<3;i++){
            if(Key(tab,new[]{"Thống kê","Diễn biến","Nổi bật"}[i],reportTab==i)){reportTab=i;scroll.y=0;}
            tab.x+=tab.width+4;
        }
        if(indexedReport!=report)IndexReport();
        if(reportTab==0){
            void Stat(string key,string title){
                int a=(int)teams[0][key],b=(int)teams[1][key];
                string StatValue(int i,int value)=>key=="controlledTicks"?(a+b>0?$"{Mathf.RoundToInt(value*100f/(a+b))}%":"—"):key=="attempts"?$"{teams[i]["completions"]}/{value}":value.ToString();
                var r=Row(30);Fill(r,Hue("0B3A39"));
                TextAt(new Rect(9,r.y,r.width*.25f,26),StatValue(0,a),14,"7CD5FF",true);
                TextAt(new Rect(r.width*.29f,r.y,r.width*.49f,26),title,13);
                TextAt(new Rect(r.width*.81f,r.y,r.width*.19f,26),StatValue(1,b),14,"FF896A",true);
                if(a+b>0){Fill(new Rect(0,r.yMax-3,r.width,3),Hue("F65338"));Fill(new Rect(0,r.yMax-3,r.width*a/(a+b),3),Hue("65CDFF"));}
            }
            Stat("shots","Dứt điểm");Stat("onTarget","Trúng đích");Stat("controlledTicks","Kiểm soát bóng");Stat("attempts","Chuyền đúng / tổng");
            Stat("corners","Phạt góc");Stat("fouls","Phạm lỗi");Stat("offsides","Việt vị");Stat("yellow","Thẻ vàng");Stat("red","Thẻ đỏ");
        }else foreach(var item in momentsLog)if(reportTab==1||item.highlight)Info(item.label,item.highlight);
        if(ActionRow("Xác minh bằng mô phỏng lại")){
            Call("pitch",new JObject{["historyDir"]=HistoryPath,["replayReport"]=report["id"]});
            verification="Đã xác minh trận đấu";
        }
        if(verification!="")Info(verification);
        if(batch==null&&ActionRow("‹   Lịch sử trận đấu"))Reports();
    }
}
