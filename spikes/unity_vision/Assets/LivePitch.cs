using System;
using System.Linq;
using Newtonsoft.Json.Linq;
using UnityEngine;
public partial class VisionPitch {
    JToken batch,roster,report,history,pointOptions;
    long session;
    int tick,controlled;
    float frame;
    bool training,pausedPitch;
    string scenario="career",pitchRole="forward";
    int pitchRate=1;
    string LabelAction(JToken a){
        string key=a.Type==JTokenType.String?(string)a:(string)a["type"];
        string who=a is JObject&&Present(a["i"])?" · "+roster[(int)a["i"]]:"";
        int digit=key.IndexOfAny("0123456789".ToCharArray());
        if(digit>0&&int.TryParse(key.Substring(digit),out int id)&&id<roster.Count()){
            who=" · "+roster[id];key=key.Substring(0,digit);
        }
        return (key switch{
            "press"=>"Áp sát","cover"=>"Bọc lót","slide"=>"Xoạc","tackle"=>"Tắc bóng",
            "offsideTrap"=>"Bẫy việt vị","hold"=>"Giữ vị trí","support"=>"Hỗ trợ","wide"=>"Dạt biên",
            "run"=>"Chạy sâu","runTo"=>"Chạy tới đây","drop"=>"Lùi lại","auto"=>"Tự động",
            "shoot"=>"Sút","feint"=>"Đảo chân","takeOn"=>"Qua người","forward"=>"Rê tiến",
            "up"=>"Rê trái","down"=>"Rê phải","retreat"=>"Rê lùi","pass"=>"Chuyền",
            "lead"=>"Chọc khe","wall"=>"Bật tường","curl"=>"Xoáy trái","bend"=>"Xoáy phải",
            "cross"=>"Căng ngang","carryTo"=>"Rê tới đây","passTo"=>"Chuyền tới đây",
            "loftToFeet"=>"Chuyền bổng","groundToFeet"=>"Chuyền sệt","loftThrough"=>"Chọc khe bổng",
            "runBeyond"=>"Chạy vượt bóng","layTo"=>"Nhả bóng","curlTo"=>"Xoáy trái","bendTo"=>"Xoáy phải",
            _=>key
        })+who;
    }
    string ResumeFile=>System.IO.Path.Combine(saveRoot??Application.persistentDataPath,"pitch-v1.json");
    JObject journal;
    int turn,inspect,wide;
    float practiceTime;
    JToken previousBatch,previousRoster,previousRatings,ratings,reserves;
    bool assist;
    string[] modes={null,"central","defend","attackPress","attackCover"};
    string[] modeNames={"Toàn sân","Mất bóng trung lộ","3 đấu 2 · Phòng ngự","3 đấu 2 · Áp sát","3 đấu 2 · Ép góc"};
    string ActivePitchJournal=>liveTap?LiveTapResumeFile:momentFixture?MomentResumeFile:ResumeFile;
    static void WritePitchJournal(string path,JObject value){
        string tmp=path+".tmp";
        using(var stream=new System.IO.FileStream(tmp,System.IO.FileMode.Create,System.IO.FileAccess.Write)){
            byte[] bytes=System.Text.Encoding.UTF8.GetBytes(value.ToString(Newtonsoft.Json.Formatting.None));
            stream.Write(bytes,0,bytes.Length);
            stream.Flush(true);
        }
        if(System.IO.File.Exists(path))System.IO.File.Replace(tmp,path,null);
        else System.IO.File.Move(tmp,path);
    }
    void SavePitch(){
        if(journal!=null)WritePitchJournal(ActivePitchJournal,journal);
    }
    void ResumePitch(){
        momentFixture=false;PendingMoment=null;
        var saved=JObject.Parse(System.IO.File.ReadAllText(ResumeFile));
        var req=(JObject)saved["config"];
        scenario=(string)req["scenario"];pitchRole=(string)req["role"];
        training=false;StartBatch(req);
        foreach(JObject cmd in saved["commands"])RunPitch(cmd,false);
        journal=saved;Go(Page.Pitch);
    }
    void StartBatch(JObject req){
        var data=Call("pitch",req);
        liveTap=(bool?)req["liveTap"]==true;
        pitchRate=1;attackDemo=false;reversed=false;subPending=false;activeWide=training?wide:0;activeDemo=(string)req["shortDemo"];bodies=data[1]["bodies"];
        session=(long)data[0];batch=data[1];roster=data[2];ratings=data[3];inspect=controlled=(int)data[4];
        tick=batch["frames"].Count()-1;frame=0;pausedPitch=false;pointOptions=null;report=null;
        previousBatch=reserves=null;practiceTime=0;assist=false;turn=0;
    }
    void OpenPitch(bool practice,string demo=null){
        momentFixture=false;PendingMoment=null;
        training=practice;
        var req=new JObject{["seed"]=seed,["mobileRules"]=true,["training"]=practice,
            ["shortClock"]=!practice,["role"]=pitchRole,["scenario"]=scenario,["engineVersion"]=2};
        journal=null;
        if(demo!=null)req["shortDemo"]=demo;
        if(practice&&wide>0)req["wideMode"]=modes[wide];
        if(practice&&scenario=="career"&&System.IO.File.Exists(SavePath))req["savePath"]=SavePath;
        if(!practice&&demo==null){
            req["guarded"]=true;req["portableMath"]=true;req["kickoffBackPass"]=true;
            if(scenario=="career"&&System.IO.File.Exists(SavePath)){
                System.IO.File.Copy(SavePath,ResumeFile+".snapshot",true);
                req["snapshotPath"]=ResumeFile+".snapshot";
            }else if(scenario=="career")req["defaultRoster"]=true;
        }
        StartBatch(req);
        if(req["guarded"]!=null){
            req["resumeMatchId"]=Call("pitch",new JObject{["id"]=session,["sync"]=true})["matchId"];
            journal=new JObject{["config"]=req,["commands"]=new JArray()};
            SavePitch();
        }
        Go(Page.Pitch);
    }
    JToken SendPitch(string name,JToken value){
        var cmd=new JObject{[name]=value};
        if(name=="saveReport")cmd["historyDir"]=HistoryPath;
        return Dispatch(cmd);
    }
    JToken Dispatch(JObject cmd){
        var msg=(JObject)cmd.DeepClone();
        msg["id"]=session;msg["tick"]=tick;msg["turn"]=turn;
        return Call("pitch",msg);
    }
    void RunPitch(JObject cmd,bool save=true){
        var next=Dispatch(cmd);
        turn++;
        if(cmd["undo"]!=null){
            tick=(int)next;batch=previousBatch;roster=previousRoster;ratings=previousRatings;
            previousBatch=null;frame=batch["frames"].Count()-1;
            if(momentFixture&&tick==momentFixtureTick)CommittedMomentCount=0;
        }else{
            if(cmd["continue"]==null){
                previousBatch=batch;previousRoster=roster.DeepClone();previousRatings=ratings.DeepClone();
            }
            if(cmd["substitute"]!=null){
                int slot=(int)cmd["substitute"];
                roster[slot]=next["name"];ratings[slot]=next["ratings"];
            }else{
                batch=next;frame=0;tick=(int?)next["endTick"]??(tick+next["frames"].Count());
            }
        }
        pointOptions=reserves=null;scroll.y=0;
        if(save&&journal!=null){((JArray)journal["commands"]).Add(cmd);SavePitch();}
    }
    void AdvancePitch(JToken option){
        RunPitch(option==null?new JObject{["continue"]=true}:new JObject{["pick"]=option});
    }
    int activeWide;
    bool passingGesture;
    Vector2 passOrigin;
    bool PassGesture(Rect area){
        var ev=Event.current;
        if(pointOptions==null||inspect==controlled||!pointOptions.Any(a=>a.Type==JTokenType.String&&(string)a=="pass"+inspect)){
            passingGesture=false;return false;
        }
        bool lead=pointOptions.Any(a=>a.Type==JTokenType.String&&(string)a=="lead"+inspect);
        Vector2 center=new Vector2(Mathf.Clamp(targetAt.x,21,area.width-21),Mathf.Clamp(targetAt.y,21,area.height-21));
        int id=GUIUtility.GetControlID(67471,FocusType.Passive);
        if(ev.type==EventType.MouseDown&&Vector2.Distance(ev.mousePosition,center)<24){
            passingGesture=true;passOrigin=ev.mousePosition;GUIUtility.hotControl=id;ev.Use();
        }
        Vector2 drag=passingGesture?ev.mousePosition-passOrigin:Vector2.zero;
        if(ev.type==EventType.MouseDrag&&passingGesture)ev.Use();
        if(ev.type==EventType.MouseUp&&passingGesture){
            passingGesture=false;GUIUtility.hotControl=0;ev.Use();
            if(drag.magnitude<14||lead){AdvancePitch((drag.magnitude<14?"pass":"lead")+inspect);pausedPitch=false;}
            return true;
        }
        center+=Vector2.ClampMagnitude(drag,55);
        center.x=Mathf.Clamp(center.x,20,area.width-20);center.y=Mathf.Clamp(center.y,20,area.height-20);
        Spot(center,40,HudInk);Spot(center,35,drag.magnitude<14?HudGold:HudCoral);
        Type(new Rect(center.x-16,center.y-16,32,32),drag.magnitude<14?"CHUYỀN":lead?"KHE":"×",12,Petrol,TextAnchor.MiddleCenter);
        return passingGesture;
    }
    string activeDemo;
    JToken bodies;
    bool reversed,subPending;
    Vector2 targetAt;
    void SaveFinalReport(){
        report=SendPitch("saveReport",true);
        System.IO.File.Delete(ActivePitchJournal);journal=null;reportTab=0;
    }
    void TickPitch(){
        if(attackDemo){TickAttack();return;}
        if(pausedPitch||batch==null||error!=""||(training&&practiceTime>=90))return;
        int end=batch["frames"].Count()-1;
        if(frame<end){
            float dt=Mathf.Min(.05f,Time.unscaledDeltaTime);
            practiceTime+=dt;
            int rate=training&&(int)batch["frames"][(int)frame]["dead"]>0?Mathf.Min(4,pitchRate):pitchRate;
            frame=Mathf.Min(end,frame+dt*5*rate);return;
        }
        if((bool)batch["finished"]){
            if(journal!=null&&report==null&&(string)batch["terminal"]!="abandoned"){
                try{SaveFinalReport();}catch(Exception e){error=e.Message;}
            }
            return;
        }
        if(reserves!=null)return;
        if(subPending&&Present(batch["restart"])){subPending=false;pausedPitch=true;scroll.y=240;return;}
        try{
            if(!Present(batch["decision"]))AdvancePitch(null);
            else if(assist&&(string)batch["decision"]["kind"]=="ball"&&batch["decision"]["options"].Any(a=>a.Type==JTokenType.String&&(string)a=="auto"))AdvancePitch("auto");
        }catch(Exception e){error=e.Message;}
    }
    void BoardStroke(Rect r,Color c,float width=1){
        Fill(new Rect(r.x,r.y,r.width,width),c);Fill(new Rect(r.x,r.yMax-width,r.width,width),c);
        Fill(new Rect(r.x,r.y,width,r.height),c);Fill(new Rect(r.xMax-width,r.y,width,r.height),c);
    }
    void ShirtToken(Vector2 p,int n,float size,string dye,bool highlight){
        if(highlight)Spot(p,size+6,Hue("FFD85A"));
        Spot(p,size+2,Hue("052732"));Spot(p,size,Hue(dye));
        int fs=Mathf.RoundToInt(size*.67f);
        TextAt(new Rect(p.x-(n>9?.55f:.29f)*fs,p.y-size,2*size,2*size),n.ToString(),fs,"052732",true);
    }
    void DrawBoard(Rect r,JToken f,JToken next,bool waiting){
        bool narrow=activeWide>1;
        var chalk=new Color(1,.98f,.81f,.76f);
        float z=Mathf.Min(r.width/(narrow?59:112),r.height/(narrow?55:74));
        var origin=narrow?new Vector2(82,24):new Vector2(52.5f,34);
        float scale=reversed?-z:z;
        GUI.BeginGroup(r);
        try{
            var area=new Rect(0,0,r.width,r.height);
            Vector2 Pos2(float x,float y)=>area.center+(new Vector2(x,y)-origin)*scale;
            Rect Box(float x,float y,float x2,float y2){
                var a=Pos2(x,y);var b=Pos2(x2,y2);
                return Rect.MinMaxRect(Mathf.Min(a.x,b.x),Mathf.Min(a.y,b.y),Mathf.Max(a.x,b.x),Mathf.Max(a.y,b.y));
            }
            Vector2 At(int i){
                Vector2 Read(JToken xy)=>Pos2((float)xy[i*2],(float)xy[i*2+1]);
                return Vector2.Lerp(Read(f["xy"]),Read(next["xy"]),(bool?)next["reset"]==true?0:frame-(int)frame);
            }
            Fill(area,Hue("092D30"));
            for(int i=0;i<14;i++)Fill(Box(7.5f*i,0,7.5f*(i+1),68),Hue(i%2==0?"086553":"127963"));
            BoardStroke(Box(0,0,105,68),chalk);
            if(!narrow){
                Fill(Box(52.35f,0,52.65f,68),chalk);
                Spot(Pos2(52.5f,34),3,Color.white);
                for(int i=0;i<96;i++){float a=i*Mathf.PI/48;Spot(Pos2(52.5f+9.15f*Mathf.Cos(a),34+9.15f*Mathf.Sin(a)),1.9f,chalk);}
            }
            for(int s=0;s<=1;s++){
                int line=s*105,dir=1-2*s;
                BoardStroke(Box(line,13.84f,line+dir*16.5f,54.16f),chalk);
                BoardStroke(Box(line,24.84f,line+dir*5.5f,43.16f),chalk);
                BoardStroke(Box(line,30.34f,line-dir*2,37.66f),Color.white,1.6f);
                Spot(Pos2(line+dir*11,34),2.7f,chalk);
                for(int j=-18;j<=18;j++){
                    float a=j*.0513f;Spot(Pos2(line+dir*(11+9.15f*Mathf.Cos(a)),34+9.15f*Mathf.Sin(a)),1.6f,chalk);
                }
            }
            JToken vision=waiting?batch["decision"]["vision"]:null;
            if(Present(vision)){
                float half=(float)vision["halfAngle"],heading=(float)vision["heading"],radius=(float)vision["radius"];
                for(int j=-12;j<=12;j++){
                    float a=(heading+half*j/12)*Mathf.Deg2Rad;
                    var delta=new Vector2(Mathf.Cos(a),Mathf.Sin(a))*scale*radius;
                    for(int k=1;k<=9;k++)Spot(At(controlled)+delta*k/9f,k==9?3:2,new Color(.99f,.89f,.45f,.48f));
                }
            }
            if(pointOptions!=null&&pointOptions.HasValues){
                for(int j=1;j<=12;j++)Spot(Vector2.Lerp(At(controlled),targetAt,j/12f),2.6f,Hue("FFDF64"));
                Spot(targetAt,10,Color.white);Spot(targetAt,6,Hue("FF7654"));
            }
            int mask=(int?)f["dismissedMask"]??0;
            for(int i=0;i<22;i++){
                if((mask&(1<<i))!=0||!area.Contains(At(i)))continue;
                float diameter=Mathf.Clamp((2.8f+((float)bodies[i][1]-63)*.046f)*z,11,18);
                var p=At(i);float a=(float)f["head"][i]*Mathf.Deg2Rad;
                Spot(p+new Vector2(2,3),diameter,new Color(0,0,0,.26f));
                Spot(p+new Vector2(Mathf.Cos(a),Mathf.Sin(a))*Mathf.Sign(scale)*(diameter/2+2),4,Hue("FFF3CE"));
                ShirtToken(p,i%11+1,diameter,i==0?"FBD45B":i==11?"CEB3FF":i<11?"7CD5FF":"FF896A",i==controlled||i==inspect);
            }
            var ballAt=At(22)+(Present(f["owner"])?Vector2.right*6:Vector2.zero);
            Spot(ballAt,7,new Color(0,0,0,.5f));
            ballAt.y-=Mathf.Clamp((float?)f["height"]??0,0,8)*z;
            Spot(ballAt,9,Hue("052732"));Spot(ballAt,6,Color.white);
            if((bool?)f["goal"]==true)Tag(new Rect(area.center.x-52,area.center.y-17,104,34),"VÀO!",true,21);
            if(waiting&&PassGesture(area))return;
            if(Hit(area)){
                targetAt=Event.current.mousePosition;
                inspect=controlled;float best=13;
                for(int i=0;i<22;i++){
                    float d=Vector2.Distance(At(i),targetAt);
                    if(d<best&&(mask&(1<<i))==0){best=d;inspect=i;}
                }
                reserves=null;
                var point=(targetAt-area.center)/scale+origin;
                if(waiting&&best<13&&inspect!=controlled&&inspect/11==controlled/11&&(string)batch["decision"]["kind"]=="ball"){
                    pointOptions=new JArray(batch["decision"]["options"].Where(a=>a.Type==JTokenType.String&&((string)a=="pass"+inspect||(string)a=="lead"+inspect)));
                    targetAt=At(inspect);
                }else pointOptions=waiting&&(best>=13||inspect!=controlled)?Dispatch(new JObject{["x"]=Mathf.Clamp(point.x,0,105),["y"]=Mathf.Clamp(point.y,0,68)}):null;
            }
        }finally{GUI.EndGroup();}
    }
    void DrawLivePitch(){
        if(!marker)marker=DiscTexture(false);
        if(attackDemo){DrawAttack();return;}
        var frames=batch["frames"];int end=frames.Count()-1;
        int index=Mathf.Min(end,(int)frame);var f=frames[index];
        bool expired=training&&practiceTime>=90;
        bool finished=index==end&&(bool)batch["finished"];
        bool waiting=!expired&&!finished&&index==end&&Present(batch["decision"]);
        var r=Row(214);r.width=Mathf.Min(panelWidth*.68f,343);
        DrawBoard(r,f,frames[Mathf.Min(end,index+1)],waiting);
        if(batch["frames"]!=frames)return;
        var bar=new Rect(r.xMax+8,r.y,panelWidth-r.width-8,38);
        int period=(int)f["clock"][0],ticks=(int)f["clock"][1];
        string clock=ticks>=13500?$"{period*45}+{(ticks-13500)/300}′":$"{(period-1)*45+ticks/300:00}:{ticks/5%60:00}";
        Fill(bar,Hue("FFDF73"));
        TextAt(new Rect(bar.x+6,bar.y,bar.width-10,bar.height),$"{f["score"][0]}–{f["score"][1]}   {clock}",bar.width>145?20:14,"052732",true);
        bar.y+=42;bar.height=24;
        TextAt(bar,training?$"TẬP  /  {Mathf.CeilToInt(Mathf.Max(0,90-practiceTime))} giây":$"HIỆP {period}    ·    SÚT  {f["shots"][0]}–{f["shots"][1]}",11,"FFCE55",true);
        bar.y+=26;bar.height=65;
        TextAt(bar,finished?"Hết trận":(string)f["caption"],13);
        bar.y+=67;bar.height=29;
        if(Key(bar,pausedPitch?"Tiếp tục":"Tạm dừng"))pausedPitch=!pausedPitch;
        bar.y+=32;
        if(Key(bar,"Tốc độ ×"+pitchRate))pitchRate=training?pitchRate switch{1=>4,4=>30,30=>60,_=>1}:pitchRate==1?2:pitchRate==2?4:1;
        if(expired)Info("Hết 90 giây tập luyện");
        else if(finished){
            if((string)batch["terminal"]=="abandoned")Info("Trận bị dừng");
            else if(journal!=null&&ActionRow("Lưu và xem báo cáo",true)){
                SaveFinalReport();Go(Page.Report);return;
            }else if(report!=null&&ActionRow("Báo cáo trận đấu")){Go(Page.Report);return;}
            if(activeDemo!=null&&ActionRow("Chơi lại tình huống",true)){OpenPitch(false,activeDemo);return;}
        }else if(waiting){
            var dec=batch["decision"];
            bool pointed=pointOptions!=null&&pointOptions.HasValues;
            var actions=pointed?pointOptions:dec["options"];
            TextAt(Row(19),pointed&&inspect!=controlled?"Chạm để chuyền · Kéo để chọc khe nếu có":pointed?"ĐIỂM ĐÃ CHỌN":(string)dec["kind"]=="ball"?"Chạm sân để chuyền hoặc rê bóng   ·   Chấm vàng là tầm nhìn":(bool?)dec["defending"]==true?"Chọn cách ngăn đối thủ":"Chạm sân để chọn điểm chạy",12,"FBD45B",true);
            int i=0;Rect key=default;
            foreach(var a in actions.OrderByDescending(o=>o.Type==JTokenType.String&&(string)o=="shoot")){
                if(i%3==0){key=Row();key.width=(key.width-10)/3;}
                bool shoot=a.Type==JTokenType.String&&(string)a=="shoot";
                if(Key(key,shoot?$"Sút  ·  {(float?)dec["range"]:0} m":LabelAction(a),shoot||pointed)){AdvancePitch(a);pausedPitch=false;return;}
                key.x+=key.width+5;i++;
            }
            if(pointed&&ActionRow("Tất cả lựa chọn"))pointOptions=null;
        }
        if(previousBatch!=null&&report==null&&ActionRow("Hoàn tác")){RunPitch(new JObject{["undo"]=true});return;}
        if(ActionRow(assist?"AI hỗ trợ bật":"AI hỗ trợ tắt"))assist=!assist;
        if(activeWide==1&&ActionRow("Đảo hướng sân"))reversed=!reversed;
        Section("ĐANG ĐIỀU KHIỂN   /   "+roster[controlled],"Hồ sơ trên sân");
        int change=Pair("‹   "+roster[inspect],"Cầu thủ tiếp theo   ›");
        if(change>=0){inspect=(inspect+(change==0?21:1))%22;reserves=null;}
        var stats=ratings[inspect];
        MetricRow("Tốc độ",stats[0].ToString(),"Chuyền ngắn",stats[1].ToString(),"Dứt điểm",stats[2].ToString());
        MetricRow("Phản ứng",stats[3].ToString(),"Chiều cao",bodies[inspect][0]+" cm","Cân nặng",bodies[inspect][1]+" kg");
        if(journal!=null&&!finished){
            if(index==end&&Present(batch["restart"])){
                if(ActionRow("Thay người")){reserves=SendPitch("bench",inspect/11);pausedPitch=true;}
                if(reserves!=null)foreach(var sub in reserves)if(ActionRow((string)sub["name"])){
                    RunPitch(new JObject{["substitute"]=inspect,["reserve"]=sub["id"]});pausedPitch=false;return;
                }
            }else if(ActionRow(subPending?"Hủy dừng chờ thay người":"Dừng khi bóng chết để thay người"))subPending=!subPending;
        }
        Section("ÁP DỤNG KHI CHƠI LẠI","Thiết lập sân");
        if(training&&ActionRow(modeNames[wide]))wide=(wide+1)%modes.Length;
        if(ActionRow("Vị trí   /   "+(pitchRole=="forward"?"Tiền đạo":pitchRole=="midfielder"?"Tiền vệ":"Hậu vệ")))pitchRole=pitchRole=="forward"?"midfielder":pitchRole=="midfielder"?"defender":"forward";
        if(ActionRow("Đội hình   /   "+(scenario=="career"?"Hiện tại":scenario=="strongWeak"?"Mạnh gặp yếu":"Mạnh gặp mạnh")))scenario=scenario=="career"?"strongWeak":scenario=="strongWeak"?"strongStrong":"career";
        if(ActionRow(confirmNew?"Xác nhận thay trận đang lưu":"Chơi lại với thiết lập trên")){
            if(journal!=null&&!confirmNew)confirmNew=true;else OpenPitch(training,activeDemo);
        }
    }
}
