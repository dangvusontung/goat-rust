using System;
using System.IO;
using System.Linq;
using UnityEngine;
using Newtonsoft.Json.Linq;

public partial class VisionPitch {
    bool trialContract,trialShort,deep,bench,trialFast,trialAuto,trialPlaying;
    int pressure=35;
    float advanceAt;
    uint trialSeed=42;
    string trialSeedInput="42";
    void TrialRun(int index=-1){
        if(index>=0)commands.Add(index);
        else {trialPlaying=false;trialAuto=false;commands.Clear();}
        trial=trialContract?Call("contract",index<0?0:commands.Count>1?index+3:index+1):Call("trial",trialSeed,trialShort,deep,bench,pressure,new JArray(commands));
        Go(Page.Trial);
        advanceAt=Time.unscaledTime+(trialFast?.11f:.85f);
    }
    void StartTrial(){
        if(!uint.TryParse(trialSeedInput,out trialSeed)){error="Nhập seed từ 0 đến 4294967295.";return;}
        commands.Clear();trialPlaying=true;trialAuto=false;
        trial=Call("trial",trialSeed,trialShort,deep,bench,pressure,new JArray(commands));
        advanceAt=Time.unscaledTime;Go(Page.Trial);
    }
    void TickTrial(){
        if(trialContract||!trialPlaying||trial==null||(bool)trial["done"]||Time.unscaledTime<advanceAt||!Application.isFocused)return;
        bool needsChoice=trial["choices"].HasValues;
        if(needsChoice&&!trialAuto)return;
        try{
            commands.Add(needsChoice?-2:-1);
            trial=Call("trial",trialSeed,trialShort,deep,bench,pressure,new JArray(commands));
            advanceAt=Time.unscaledTime+(trialFast?.11f:.85f);
        }catch(Exception e){error=e.Message;trialPlaying=false;}
    }
    void TrialPage(){
        if(!trialPlaying&&!trialContract){
            Section("CHIẾN THUẬT   /   15 PHÚT","Thiết lập trận thử");
            TextAt(Row(19),"SEED    /    0 – 4294967295",12,"FFD451",true);
            trialSeedInput=InputLine(trialSeedInput);
            int style=Pair(trialShort?"Phối hợp ngắn":"Trực diện",deep?"Phòng ngự thấp":"Dâng cao");
            if(style==0)trialShort=!trialShort;else if(style==1)deep=!deep;
            if(ActionRow(bench?"Dự bị   ·   Theo dõi":"Đá chính   ·   Tiền đạo"))bench=!bench;
            var r=Row(31);
            TextAt(new Rect(0,r.y,142,31),"Sức ép   /   "+pressure,14,"FFF1CA",true);
            pressure=Mathf.RoundToInt(GUI.HorizontalSlider(new Rect(144,r.y+7,r.width-154,22),pressure,0,100));
            if(ActionRow("Bắt đầu trận",true))StartTrial();
            return;
        }
        var heading=((string)trial["title"]).Split('\n');
        Section(trialContract?"HỢP ĐỒNG":"TRẬN THỬ   /   "+trialSeed,heading[0]);
        if(heading.Length>1)Info(heading[1]);
        if(!trialContract&&!(bool)trial["done"]){
            int pick=Pair(trialFast?"Tua nhanh   /   Bật":"Tua nhanh   /   Tắt",trialAuto?"Tự đá   /   Bật":"Tự đá   /   Tắt");
            if(pick==0)trialFast=!trialFast;else if(pick==1)trialAuto=!trialAuto;
        }
        if(!string.IsNullOrEmpty((string)trial["cue"]))Info((string)trial["cue"]);
        if(!trialAuto){
            int j=0;
            foreach(var a in trial["choices"]){if(ActionRow((string)a)){TrialRun(j);return;}j++;}
        }
        if((bool)trial["done"]){
            if(ActionRow(trialContract?"Đàm phán lại":"Thử lại cùng seed",true)){
                if(trialContract)TrialRun();else StartTrial();return;
            }
            if(ActionRow("Đổi thiết lập")){trialContract=false;TrialRun();return;}
        }
        foreach(var a in trial["history"])Info((string)a);
    }
    void DrawPage(){
        switch(page){
        case Page.Menu: return;
        case Page.Create:CreationPage();break;
        case Page.Nation:case Page.Role:case Page.Club:SelectSetupItem();break;
        case Page.Home:Dashboard();break;
        case Page.Player:PlayerCard();break;
        case Page.Train:TrainingPage();break;
        case Page.Match:MatchPage();break;
        case Page.Table:DrawStandings();break;
        case Page.Country:DrawNational();break;
        case Page.Season:SeasonPage();break;
        case Page.Legacy:case Page.Retired:DrawLegacy(page==Page.Retired);break;
        case Page.Trial:TrialPage();break;
        case Page.Pitch:DrawLivePitch();break;
        case Page.Report:DrawReports();break;
        }
    }
    bool CompleteSeason=>(int)career["season_round"]>=(int)career["rounds_per_season"];
    void Dashboard(){
        var s=career;
        Section($"MÙA {s["season_number"]}   /   {s["div_name"]}",$"{s["player_name"]}    ·    {positions[(int)s["position"]]}");
        MetricRow("OVR",(string)s["ovr"],"Thể lực",(string)s["energy"],"Phong độ",(string)s["form"]);
        if((int)s["injury_weeks"]>0)Info("Chấn thương   /   "+s["injury_weeks"]+" tuần");
        if((bool)s["is_suspended"])Info("Đang bị treo giò");
        var next=s["week_fixtures"].FirstOrDefault(f=>!(bool)f["played"]);
        if(next!=null)Info($"{next["date"]}   ·   {next["opponent"]}   /   {((bool)next["is_home"]?"Sân nhà":"Sân khách")}");
        int nav=Pair(CompleteSeason?"Tổng kết mùa":next==null?"Lịch đấu":"Vào trận","Giáo án");
        if(nav==0){if(CompleteSeason)OpenSeason();else Go(Page.Match);return;}
        if(nav==1){Go(Page.Train);return;}
        MetricRow("Ra sân",(string)s["season_matches"],"Bàn thắng",(string)s["season_goals"],"Thẻ vàng",(string)s["yellow_cards_season"]);
        if(ActionRow(saveMessage==""?"Lưu sự nghiệp":saveMessage)){
            ManualSave();
        }
        foreach(var e in s["last_events"])Info((string)e);
        Section("HỢP ĐỒNG",(string)s["club_name"]);
        MetricRow("Số mùa còn lại",(string)s["contract_seasons_left"],"Lương năm",((long)s["wage_annual"]).ToString("N0"),"Tích lũy",((long)s["savings"]).ToString("N0"));
        if(ActionRow("Yêu cầu chuyển nhượng")){Refresh(Call("request"));return;}
        if(OfferRows())return;
        if(confirmNew){
            Info("Giải nghệ sẽ kết thúc sự nghiệp này.");
            int decision=Pair("Tiếp tục thi đấu","Xác nhận giải nghệ");
            if(decision==0)confirmNew=false;
            if(decision==1)Refresh(Call("retire"));
        }else if(ActionRow("Giải nghệ"))confirmNew=true;
    }
    void TrainingPage(){
        var s=career;
        Section($"TUẦN {(int)s["calendar_week"]+1} / {s["calendar_weeks"]}",(bool)s["is_break_week"]?"Tuần nghỉ":"Giáo án tuần");
        Meter("Thể lực",(int)s["energy"],100);
        if(CompleteSeason){
            if(ActionRow("Tổng kết mùa",true)){OpenSeason();return;}
        }else{
            Info((bool)s["week_training_done"]?"Đã hoàn thành buổi tập tuần này.":"Chọn các chỉ số muốn cải thiện rồi lưu giáo án.");
            int advance=Pair("Qua tuần","Tập 5 tuần");
            if(advance>=0){Refresh(advance==0?Call("week"):Call("weeks",5));scroll.y=0;return;}
            intensity=Segments(intensity,"Nhẹ","Vừa","Nặng");
            if(focus.Count>0&&ActionRow("Lưu giáo án   /   "+focus.Count+" chỉ số",true)){
                Refresh(Call("train",new JArray(focus.OrderBy(i=>i)),intensity));return;
            }
            var attrs=summary["attrs"];
            for(int n=0;n<attrs.Count();n+=2){
                var box=Row(34);box.width=(box.width-5)/2;
                for(int k=n;k<Mathf.Min(n+2,attrs.Count());k++){
                    if(Key(box,$"{attrs[k]["name"]}    ·    {attrs[k]["current"]}",focus.Contains(k))&&!focus.Remove(k))focus.Add(k);
                    box.x+=box.width+5;
                }
            }
        }
        foreach(var e in s["last_events"])Info((string)e);
        foreach(var e in s["last_flashpoints"])Info((string)e["label"]);
    }
    void RecordChoice(JToken v,int choice){
        int delta=(int)v["output_delta"];
        string note=(bool)v["success"]?"Thành công":"Không thành công";
        if((bool)v["goal_for"])note+="   ·   Ghi bàn";
        if((bool)v["goal_against"])note+="   ·   Thủng lưới";
        if((bool)v["red_card"])note+="   ·   Thẻ đỏ";
        else if((bool)v["yellow_card"])note+="   ·   Thẻ vàng";
        notice=$"{beat["minute"]}'    {beat["choices"][choice]["text"]}    /    {note}   {delta:+0;-0;0}\n{v["outcome_text"]}   ·   {v["goals_for"]} – {v["goals_against"]}";
        choiceLog.Insert(0,notice);
        if(Present(v["game_state"]))formChange=$"Phong độ   {career["form"]}  ›  {v["game_state"]["form"]}";
    }
    void MatchPage(){
        var s=career;
        if(Present(beat)){
            Section($"TÌNH HUỐNG {beat["beat_number"]}/{beat["total_beats"]}   ·   PHÚT {beat["minute"]}",$"{beat["goals_for"]} – {beat["goals_against"]}    /    {beat["opp_name"]}");
            DrawZone();
            Info((string)beat["setup"]);
            int k=0;
            foreach(var c in beat["choices"]){
                var skill=summary["attrs"].FirstOrDefault(a=>(string)a["name"]==(string)c["primary_attr"]);
                string rating=skill==null?"—":(string)skill["current"];
                if(Key(Row(50),$"{c["text"]}\n{c["primary_attr"]} {rating}   ·   Độ khó {c["difficulty"]}")){
                    PickBeat(k);return;
                }
                k++;
            }
            foreach(string action in choiceLog)Info(action);
            return;
        }
        if(Present(result)){
            Section("HẾT GIỜ",$"{result["goals_for"]} – {result["goals_against"]}    /    {result["rating_label"]}");
            MetricRow("Điểm cá nhân",(string)result["player_output"],"Thẻ vàng",(string)result["yellow_cards"],"Thẻ đỏ",(bool)result["red_card"]?"1":"0");
            if(formChange!="")Info(formChange);
            if(ActionRow("Tiếp tục",true)){result=null;notice=formChange="";choiceLog.Clear();scroll.y=0;return;}
            foreach(string action in choiceLog)Info(action);
            foreach(var m in result["moments"])Info((string)m);
            return;
        }
        if(CompleteSeason){
            if(ActionRow("Tổng kết mùa giải",true)){OpenSeason();return;}
        }else if((bool)s["is_break_week"]){
            Section("LỊCH THI ĐẤU",(int)s["season_round"]==0?"Tiền mùa giải":"Tuần nghỉ");
            if(ActionRow("Sang tuần tiếp theo",true)){Refresh(Call("week"));return;}
        }else{
            var opponent=s["week_fixtures"].FirstOrDefault(f=>!(bool)f["played"]);
            if(opponent!=null){
                bool home=(bool)opponent["is_home"];
                Section($"VÒNG {(int)s["season_round"]+1}   ·   {opponent["date"]}",home?$"{s["club_name"]}   –   {opponent["opponent"]}":$"{opponent["opponent"]}   –   {s["club_name"]}");
                MetricRow("Đối thủ",(string)opponent["opp_strength"],"Thể lực",(string)s["energy"],"Phong độ",(string)s["form"]);
            }
            bool injured=(int)s["injury_weeks"]>0;
            if(injured||(bool)s["is_suspended"])Info(injured?"Đang chấn thương":"Đang bị treo giò");
            else if(ActionRow("Thi đấu tương tác",true)){RunMatch(true);return;}
            if(ActionRow("Mô phỏng trận đấu")){RunMatch(false);return;}
        }
        if(ActionRow("Chuyền hay sút?   /   Bài tập tấn công")){OpenPitch(false,"hold");return;}
        foreach(var f in summary["fixtures"])Info($"{f["date"]}    {((bool)f["is_home"]?"Sân nhà":"Sân khách")}   ·   {f["opponent"]}",(int)f["round"]==(int)s["season_round"]);
    }
    JToken shownBeat;
    float zoneStart;
    void DrawZone(){
        var r=Row(65);
        if(Present(beat["pitch_zone"])&&(int)beat["pitch_zone"]>=0&&(int)beat["pitch_zone"]<5){
            if(shownBeat!=beat){shownBeat=beat;zoneStart=Time.unscaledTime;}
            var turf=new Rect(4,r.y+2,145,61);
            Fill(turf,Hue("11665C"));
            for(int i=0;i<10;i+=2)Fill(new Rect(turf.x+i*14.5f,turf.y,14.5f,61),Hue("12554A"));
            float[] edges={0,.16f,.4f,.6f,.84f,1};
            int zone=(int)beat["pitch_zone"];
            bool box=zone==0||zone==4;
            var region=new Rect(turf.x+turf.width*edges[zone],turf.y+(box?11:0),turf.width*(edges[zone+1]-edges[zone]),box?39:61);
            Color accent=Hue((string)beat["situation"]=="defend"?"FF7957":Gold);
            Color wash=accent;wash.a=.42f;Fill(region,wash);
            BoardStroke(turf,HudMint);
            foreach(float side in new[]{0f,1f}){
                BoardStroke(new Rect(turf.x+side*122,turf.y+11,23,39),HudMint);
                BoardStroke(new Rect(turf.x+side*137,turf.y+22,8,17),HudMint);
                BoardStroke(new Rect(turf.x-4+side*149,turf.y+26,4,9),HudMint);
            }
            Fill(new Rect(turf.center.x,turf.y,1,61),HudMint);
            BoardStroke(region,accent,1.6f);
            float t=Mathf.Clamp01((Time.unscaledTime-zoneStart)/.32f);
            Color pulse=accent;pulse.a=1-t;
            for(int j=0;j<32;j++){
                var dir=new Vector2(Mathf.Cos(j*Mathf.PI/16),Mathf.Sin(j*Mathf.PI/16));
                Spot(turf.center+dir*9,1.5f,HudMint);
                if(t<1)Spot(region.center+dir*(5+8*t),2,pulse);
            }
            Spot(region.center,10,HudInk);Spot(region.center,6,accent);
            r.x+=163;r.width-=163;
        }
        string phase=((string)beat["situation"])switch{"ball"=>"Có bóng","movement"=>"Di chuyển","defend"=>"Phòng ngự","clash"=>"Tranh chấp",_=>"Đang đá"};
        TextAt(r,$"{phase}   ›   Hướng tấn công\nThể lực {beat["stamina"]}   ·   Điểm {beat["player_output"]}",14,"FFF1CA",true);
    }
    void OpenSeason(){
        seasonStage=0;transferSettled=false;Go(Page.Season);
    }
    void SeasonPage(){
        var s=career;
        Section($"MÙA {s["season_number"]}    /    {seasonStage+1} TRÊN 5",new[]{"Tổng kết","Giải thưởng","Di sản","Hợp đồng","Mùa giải tiếp theo"}[seasonStage]);
        switch(seasonStage){
        case 0:
            MetricRow("Ra sân",(string)s["season_matches"],"Bàn thắng",(string)s["season_goals"],"Phong độ",(string)s["form"]);
            if(ActionRow("Chốt kết quả mùa giải",true)){
                Refresh(Call("end"));if(page==Page.Retired)return;
                seasonClosed=true;seasonStage++;scroll.y=0;
            }
            break;
        case 1:
            if(!summary["awards"].HasValues)Info("Không có giải thưởng mùa này.");
            foreach(var a in summary["awards"])Info($"{a["award_name"]}    /    {a["winner_name"]}   ·   {a["winner_score"]}\nÁ quân   {a["runner_up"]}    ·    Điểm của bạn   {a["pc_score"]}",(bool)a["pc_won"]);
            if(ActionRow("Xem đánh giá",true)){seasonStage++;scroll.y=0;}
            break;
        case 2:
            foreach(var a in summary["legacy"]["rankings"])Info($"{a["school_name"]}    /    #{a["rank"]} trên {a["total"]}    ·    {a["score"]} điểm");
            if(ActionRow("Đàm phán hợp đồng",true)){seasonStage++;scroll.y=0;}
            break;
        case 3:
            Info($"{s["club_name"]}   ·   {s["contract_seasons_left"]} mùa còn lại");
            if(!transferSettled&&summary["offers"].HasValues){
                if(OfferRows()){transferSettled=true;return;}
                if(ActionRow("Yêu cầu chuyển nhượng")){Refresh(Call("request"));return;}
                if(ActionRow("Ở lại CLB",true))transferSettled=true;
            }else{
                if(!transferSettled)Info("Chưa có đề nghị chuyển nhượng.");
                if(ActionRow("Tiếp tục",true)){seasonStage++;scroll.y=0;}
            }
            break;
        case 4:
            Info($"{s["club_name"]}    ·    {s["div_name"]}");
            if(ActionRow("Bắt đầu mùa giải mới",true)){
                Refresh(Call("next"));seasonClosed=false;if(page!=Page.Retired)Go(Page.Home);
            }
            break;
        }
    }
    bool OfferRows(){
        foreach(var a in summary["offers"]){
            if(Key(Row(53),$"{a["club_name"]}    /    {a["div_name"]}\nKý {a["length"]} mùa    ·    {(long)a["wage"]:N0} mỗi năm")){
                Refresh(Call("transfer",a["club_id"],a["wage"],a["length"]));return true;
            }
        }
        return false;
    }
}
