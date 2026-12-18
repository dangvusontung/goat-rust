using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    int creationStep, regionIndex, cardSide, seasonStage, preferredFoot=1, leagueFilter=-1;
    bool choosingLeague,transferSettled;
    string saveMessage="",formChange="";
    JObject countryInfo;
    string[] regions;
    readonly List<string> choiceLog=new List<string>();
    static readonly string[] positionCodes={"ST","W","WM","CAM","CM","DM","FB","CB"};
    readonly Texture2D[] rolePictures=new Texture2D[8];
    void PositionPicture(int slot,Rect r){
        if(!rolePictures[slot])rolePictures[slot]=Resources.Load<Texture2D>("pos_"+positionCodes[slot]);
        if(rolePictures[slot])GUI.DrawTexture(r,rolePictures[slot],ScaleMode.ScaleToFit);
    }
    static readonly string[] familyKeys={"pace","shooting","passing","dribbling","defending","physical"};
    static readonly string[] familyLabels={"Tốc độ","Dứt điểm","Chuyền","Rê bóng","Phòng ngự","Thể chất"};
    void SetupCreation(){
        creationStep=regionIndex=cardSide=position=club=0;
        role=nation=leagueFilter=-1;
        preferredFoot=1;
        choosingLeague=false;
        saveMessage="";
        seed=Application.isPlaying?UnityEngine.Random.Range(1,1<<30):42;
    }
    int Segments(int selected,params string[] items){
        var box=Row(35);
        box.width=(box.width-4*(items.Length-1))/items.Length;
        for(int i=0;i<items.Length;i++){
            if(Key(box,items[i],i==selected))selected=i;
            box.x+=box.width+4;
        }
        return selected;
    }
    void CreationPage(){
        Section($"HỒ SƠ MỚI   /   0{creationStep+1}   —   03",new[]{"Danh tính","Vị trí thi đấu","Câu lạc bộ đầu tiên"}[creationStep]);
        var track=Row(4);
        Fill(track,Hue("11665C"));track.width*=(creationStep+1)/3f;Fill(track,Hue("F65338"));
        if(creationStep==0){
            TextAt(Row(19),"TÊN CẦU THỦ",12,"FFD451",true);
            playerName=InputLine(playerName);
            if(ActionRow("Quốc tịch   /   "+(nation<0?"Theo CLB đầu tiên":(string)nations[nation]))){Go(Page.Nation);return;}
            if(ActionRow("Chọn vị trí   ›",true)){
                if(string.IsNullOrWhiteSpace(playerName)){error="Nhập tên cầu thủ";return;}
                creationStep++;Go(Page.Create);
            }
        }else if(creationStep==1){
            for(int j=0;j<2;j++){
                int selected=Segments(position/4==j?position%4:-1,positionCodes.Skip(j*4).Take(4).ToArray());
                if(selected>=0)position=j*4+selected;
            }
            var rolesBar=Row(41);
            PositionPicture(position,new Rect(0,rolesBar.y,41,41));
            rolesBar.x=46;rolesBar.width-=46;
            if(Key(rolesBar,positions[position]+"   /   "+(role<0?"Vai trò tự động":(string)roles[role]["name"]))){Go(Page.Role);return;}
            preferredFoot=Segments(preferredFoot,"Chân trái","Chân phải");
            TextAt(Row(19),"Chân thuận chỉ dùng ở bước tạo hồ sơ.",12,"FFF1CA");
            var dir=Pair("Chọn CLB   ›","‹   Danh tính");
            if(dir>=0){creationStep=dir==0?2:0;Go(Page.Create);}
        }else{
            var team=clubs[club];
            Info($"{playerName.Trim()}   ·   {positions[position]}   ·   {(nation<0?"Quốc tịch theo CLB":(string)nations[nation])}");
            if(ActionRow("Giải đấu   /   "+team["div_name"])){choosingLeague=true;Go(Page.Club);return;}
            if(ActionRow($"{team["name"]}   /   Sức mạnh {team["strength"]}")){
                choosingLeague=false;leagueFilter=(int)team["div_idx"];Go(Page.Club);return;
            }
            if(ActionRow(confirmNew?"Xác nhận thay bản lưu Unity":"Bắt đầu sự nghiệp",true)){
                if(File.Exists(SavePath)&&!confirmNew)confirmNew=true;
                else {Begin();choiceLog.Clear();formChange="";}
                return;
            }
            if(ActionRow("‹   Vị trí thi đấu")){creationStep=1;Go(Page.Create);}
        }
    }
    void SelectSetupItem(){
        if(page==Page.Nation&&countryInfo==null){
            var data=Resources.Load<TextAsset>("nationality_display");
            countryInfo=data?JObject.Parse(data.text):new JObject();
            regions=new[]{"Tất cả châu lục"}.Concat(countryInfo.Properties().Select(x=>(string)x.Value[0]).Distinct().OrderBy(x=>x)).ToArray();
        }
        var list=page==Page.Nation?nations:page==Page.Club?clubs:roles;
        Section("TÌM KIẾM",page==Page.Nation?"Quốc tịch":page==Page.Role?"Vai trò":choosingLeague?"Giải đấu":"Câu lạc bộ");
        filter=InputLine(filter);
        if(page==Page.Role&&ActionRow("Vai trò tự động",role<0)){role=-1;Go(Page.Create);return;}
        if(page==Page.Nation){
            var pick=Pair("Theo CLB đầu tiên",regions[regionIndex]+"   ›");
            if(pick==0){nation=-1;Go(Page.Create);return;}
            if(pick==1)regionIndex=(regionIndex+1)%regions.Length;
        }
        if(page==Page.Club&&!choosingLeague&&ActionRow(leagueFilter<0?"Mọi giải đấu":"Mở rộng tìm kiếm sang mọi giải đấu"))leagueFilter=-1;
        var seenLeagues=new HashSet<int>();
        bool found=false;
        for(int i=0;i<list.Count();i++){
            var item=list[i];
            string name=page==Page.Nation?(string)item:(string)item["name"];
            if(page==Page.Club){
                int league=(int)item["div_idx"];
                if(choosingLeague){
                    if(!seenLeagues.Add(league))continue;
                    name=(string)item["div_name"];
                }else{
                    if(leagueFilter>=0&&league!=leagueFilter)continue;
                    name+=$"   ·   {item["div_name"]}    /    {item["strength"]}";
                }
            }
            if(page==Page.Nation&&regionIndex>0&&(string)countryInfo[name]?[0]!=regions[regionIndex])continue;
            if(name.IndexOf(filter,StringComparison.OrdinalIgnoreCase)<0)continue;
            found=true;
            bool selected=page==Page.Nation?i==nation:page==Page.Role?i==role:
                choosingLeague?(int)item["div_idx"]==(int)clubs[club]["div_idx"]:i==club;
            if(page==Page.Nation?NationRow(name,selected):ActionRow(name,selected)){
                if(page==Page.Nation)nation=i;else if(page==Page.Club)club=i;else role=i;
                Go(Page.Create);return;
            }
        }
        if(!found)Info("Không tìm thấy kết quả.");
    }
    float turnedAt=-1;
    void TurnCard(int side){
        cardSide=side;turnedAt=Time.unscaledTime;scroll.y=0;
    }
    void PlayerCard(){
        int next=Segments(cardSide,"Thẻ cầu thủ","Chỉ số","Vai trò");
        if(next!=cardSide)TurnCard(next);
        var saved=GUI.matrix;
        try{
            float progress=Mathf.Clamp01((Time.unscaledTime-turnedAt)/.32f);
            float angle=1.38f*Mathf.Pow(1-progress,3);
            GUIUtility.ScaleAroundPivot(new Vector2(Mathf.Cos(angle),1),new Vector2(panelWidth*.5f,rowY+120));
            CardBody();
        }finally{GUI.matrix=saved;}
    }
    void CardBody(){
        var s=career;
        if(cardSide==0){
            var r=Row(121);Fill(r,Hue("114D48"));
            Dots(r,Jade,.5f);
            var photo=new Rect(0,r.y,Mathf.Min(145,panelWidth*.30f),r.height);
            if(!cover)cover=Resources.Load<Texture2D>("Entrance");
            if(cover)GUI.DrawTexture(photo,cover,ScaleMode.ScaleAndCrop);
            var badge=new Rect(8,r.y,39,52);
            Fill(badge,Hue(Gold));
            Type(new Rect(8,r.y,39,31),(string)s["ovr"],26,Petrol,TextAnchor.MiddleCenter);
            Type(new Rect(8,r.y+28,39,20),positionCodes[(int)s["position"]],15,Petrol,TextAnchor.MiddleCenter);
            float x=photo.width+13,w=r.width-x-10;
            float picWidth=w>240?74:38;
            PositionPicture((int)s["position"],new Rect(r.xMax-picWidth-9,r.y+11,picWidth,picWidth));
            Type(new Rect(x,r.y+9,w-picWidth,22),$"{positions[(int)s["position"]].ToUpperInvariant()}   /   {s["age_years"]} TUỔI",14,Gold);
            Type(new Rect(x,r.y+33,w-picWidth,42),((string)s["player_name"]).ToUpperInvariant(),32,Parchment);
            Flag((string)s["nationality"],new Rect(x,r.y+79,33,33));
            Type(new Rect(x+39,r.y+83,w-39,25),$"{s["club_name"]}   ·   {s["nationality"]}",16,Parchment,TextAnchor.MiddleLeft,StrongFace);
            Fill(new Rect(0,r.yMax-3,r.width,3),Hue(Vermilion));
            if(Hit(r))TurnCard(1);
            var f=summary["families"];
            for(int i=0;i<6;i+=3)MetricRow(familyLabels[i],f[familyKeys[i]].ToString(),familyLabels[i+1],f[familyKeys[i+1]].ToString(),familyLabels[i+2],f[familyKeys[i+2]].ToString());
            Info($"Thể lực {s["energy"]}   ·   Phong độ {s["form"]}   ·   "+((int)s["injury_weeks"]>0?$"Chấn thương {s["injury_weeks"]} tuần":"Khỏe mạnh"));
            string lifestyle=new[]{"Chuyên nghiệp","Cân bằng","Hào nhoáng"}[Mathf.Clamp((int)s["lifestyle"],0,2)];
            Info($"{s["div_name"]}   ·   Lương năm {(long)s["wage_annual"]:N0}   ·   {lifestyle}");
        }else if(cardSide==1){
            if(ActionRow("‹   Lật về mặt trước")){TurnCard(0);return;}
            Section("TIẾN ĐỘ","Hiện tại   /   Tiềm năng");
            foreach(var a in summary["attrs"])Meter((string)a["name"],(int)a["current"],(int)a["potential"]);
        }else{
            Section("SỞ TRƯỜNG","Độ phù hợp");
            foreach(var a in summary["roles"])Meter($"{a["name"]}   ·   {a["familiarity"]}",(int)a["rating"],100);
        }
    }
    void DrawStandings(){
        Section("BẢNG XẾP HẠNG",(string)career["div_name"]);
        void TableLine(string[] cells,bool current,bool head){
            var r=Row(31);Fill(r,Hue(current?"FFD451":head?"14534B":"0B3337"));
            float unit=r.width*.087f;
            for(int i=0;i<cells.Length;i++){
                float width=i==1?r.width-7*unit:unit;
                TextAt(new Rect(r.x+3,r.y,width-4,r.height),cells[i],panelWidth<460?11:13,current?"062D31":head?"FFD451":"FFF1CA",current||head||i==2);
                r.x+=width;
            }
        }
        TableLine(new[]{"#","CLB","Đ","Tr","T","H","B","HS"},false,true);
        foreach(var a in summary["table"]){
            int diff=(int)a["goals_for"]-(int)a["goals_against"];
            TableLine(new[]{(string)a["position"],(string)a["club_name"],(string)a["points"],(string)a["played"],(string)a["won"],(string)a["drawn"],(string)a["lost"],diff.ToString("+0;-0;0")},(bool)a["is_player_club"],false);
        }
    }
    void DrawNational(){
        var nt=summary["national"];
        if(!Present(nt)){Info("Chưa có dữ liệu đội tuyển.");return;}
        Section("ĐỘI TUYỂN QUỐC GIA",(string)nt["nationality"]);
        Flag((string)nt["nationality"],new Rect(panelWidth-96,rowY-60,50,50));
        string message=((string)nt["status"]) switch {
            "scheduled"=>$"{nt["competition"]}   ·   Tuần {(int)nt["week"]+1}",
            "completed"=>$"{nt["competition"]}   ·   {((bool)nt["called_up"]?"Được triệu tập":"Không được triệu tập")}",
            "off_year"=>"Mùa này không có giải đấu quốc tế.",
            "outside_draw"=>"Đội tuyển nằm ngoài danh sách dự giải.",
            "retired"=>"Thành tích quốc tế khi giải nghệ.",
            _=>"Chưa có báo cáo đội tuyển mùa này."
        };
        Info(message);
        if((string)nt["status"]=="completed"){
            MetricRow("Đá chính",(string)nt["starts"],"Bàn thắng",(string)nt["goals"],"Trận của đội",(string)nt["team_matches"]);
            Info($"Đội tuyển ghi {nt["team_goals"]} bàn"+((bool)nt["champion"]?"   ·   Vô địch":""));
        }
        MetricRow("Khoác áo",(string)nt["caps"],"Bàn quốc tế",(string)nt["international_goals"],"World Cup",(string)nt["world_cups"]);
        Info($"Danh hiệu châu lục   /   {nt["continental_titles"]}");
    }
    void DrawLegacy(bool retired){
        var s=career;
        var legacy=summary["legacy"];
        Section(retired?"LỜI KẾT   /   "+s["player_name"]:"DI SẢN",(string)legacy["reputation_label"]);
        MetricRow("Mùa giải",(string)s["career_seasons"],"Số trận",(string)s["career_matches"],"Bàn thắng",(string)s["career_goals"]);
        Info($"{s["age_years"]} tuổi   ·   {s["league_titles"]} lần vô địch   ·   {s["player_of_year_wins"]} lần đoạt cầu thủ của năm");
        foreach(var a in legacy["axes"])Meter((string)a["name"],(int)a["value"],100);
        DrawNational();
        Section("XẾP HẠNG","Các trường phái");
        foreach(var a in legacy["rankings"])Info($"{a["school_name"]}    ·    {a["score"]} điểm    /    #{a["rank"]} trên {a["total"]}\n{a["school_tagline"]}");
        if(!retired){
            Section("CÙNG THẾ HỆ","Những đối thủ");
            foreach(var a in summary["peers"])Info($"{a["name"]}   ·   {a["nationality"]}   ·   {a["career_goals"]} bàn / {a["career_matches"]} trận\nTrung bình {a["avg_output"]}   ·   {a["titles"]} danh hiệu",(bool)a["is_rival"]);
        }else if(ActionRow("Menu chính",true))Go(Page.Menu);
    }
}
