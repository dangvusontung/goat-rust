using System.IO;
using UnityEngine;
public partial class VisionPitch {
    bool loadConfirm,momentChoices;
    int menuGroup;
    float openedAt;
    readonly string[] menuGroups={"SỰ NGHIỆP","THI ĐẤU","TẬP LUYỆN"};
    void Entrance(float left,float right){
        float seam=Mathf.Lerp(left,right,.49f);
        float width=seam-left-16;
        float progress=Mathf.SmoothStep(0,1,Mathf.Clamp01((Time.unscaledTime-openedAt)/.85f));
        float artWidth=W-seam+27;
        float grow=12*(1-progress);
        GUI.DrawTexture(new Rect(seam-27-grow,-grow,artWidth+2*grow,400+grow*2),cover,ScaleMode.ScaleAndCrop);
        Fill(new Rect(0,0,seam-24,400),Hue(Petrol));
        Slash(new Rect(-.039f*seam,-3,seam*1.13f,412),Petrol);
        // Diagonal colour registration along the edge of the print.
        var saved=GUI.matrix;
        GUIUtility.RotateAroundPivot(Mathf.Atan2(.044f*seam,200)*Mathf.Rad2Deg,new Vector2(seam+seam*.05f,0));
        Fill(new Rect(seam+seam*.05f,0,4,420),Hue(Gold));
        Fill(new Rect(seam+seam*.05f+4,0,2,420),Hue(Vermilion));
        GUI.matrix=saved;
        Dots(new Rect(0,0,seam-24,400),Jade,.38f,6);
        float x=left+9;
        float logo=Mathf.Min(236,width*.7f);
        GUI.DrawTexture(new Rect(x,17,logo,logo/3),wordmark,ScaleMode.ScaleToFit);
        Type(new Rect(x+3,96,width-6,18),"TỪ SÂN CỎ ĐẾN HUYỀN THOẠI",13,Gold,TextAnchor.MiddleLeft,StrongFace);
        for(int i=0;i<3;i++){
            var tab=new Rect(x+i*width/3,127,width/3-4,34);
            Type(tab,menuGroups[i],17,i==menuGroup?Gold:Parchment,TextAnchor.MiddleCenter);
            Fill(new Rect(tab.x,tab.yMax,tab.width,i==menuGroup?3:1),Hue(i==menuGroup?Vermilion:"34706A"));
            if(Hit(tab)){momentChoices=galleryOpen=false;menuGroup=i;loadConfirm=confirmNew=false;error="";}
        }
        float y=176;
        bool Command(string title,string detail,bool primary=false){
            float h=primary?48:42;
            var r=new Rect(x-4,y,width,h);
            Slash(new Rect(r.x+2,r.y+3,width,h),"041F23");
            Slash(r,primary?Gold:"115550");
            Type(new Rect(x+17,y,width*.61f,h),title,primary?22:18,primary?Petrol:Parchment);
            Type(new Rect(x+width*.62f,y,width*.30f,h),detail,12,primary?Petrol:"A2D6BC",TextAnchor.MiddleRight,StrongFace);
            y+=h+7;
            return Hit(r);
        }
        if(galleryOpen){Gallery(x-4,y,width);return;}
        bool savedGame=Present(career)||File.Exists(SavePath);
        if(menuGroup==0){
            if(savedGame&&Command("TIẾP TỤC",File.Exists(RoundPath)?"DỞ TRẬN":"TỰ LƯU",true)){Resume();return;}
            if(Command("TẠO CẦU THỦ","MÙA ĐẦU",!savedGame)){Create();return;}
            if(File.Exists(ManualPath)&&Command(loadConfirm?"THAY BẢN TỰ LƯU?":"TẢI BẢN LƯU","LƯU TAY")){
                if(savedGame&&!loadConfirm){loadConfirm=true;return;}
                InitCareer();LoadManual();return;
            }
            float drillWidth=(width-7)*.5f;
            if(Key(new Rect(x-4,y,drillWidth,42),"RÊ & SÚT")){OpenDribble();return;}
            if(Key(new Rect(x+drillWidth+3,y,drillWidth,42),"QUA NGƯỜI",true)){OpenDribble(true);return;}
            y+=49;
            if(!savedGame&&Command("ĐÁ GIAO HỮU","11 V 11")){NewFriendly();return;}
        }else if(menuGroup==1){
            if(momentChoices){
                bool savedLive=File.Exists(LiveTapResumeFile);
                float half=(width-7)*.5f;
                if(savedLive){
                    if(Key(new Rect(x-4,y,half,46),"TIẾP TỤC CHẠM",true)){OpenLiveTap(0,true);return;}
                    if(Key(new Rect(x+half+3,y,half,46),confirmNew?"THAY TRẬN?":"CHẠM SÂN MỚI")){
                        if(!confirmNew){confirmNew=true;return;}
                        OpenLiveTap(Random.Range(1,1<<30));return;
                    }
                    y+=53;
                }else if(Command("CHẠM SÂN","2 × 90 GIÂY",true)){OpenLiveTap(Random.Range(1,1<<30));return;}
                bool savedMoment=CanResumeMomentMatch;
                if(savedMoment && Command("TIẾP TỤC PHA","ĐÃ LƯU")){OpenMoment(0,true);return;}
                if(savedMoment){
                    if(Key(new Rect(x-4,y,half,42),"HIỆP MỘT")){OpenMoment(2,false);return;}
                    if(Key(new Rect(x+half+3,y,half,42),"HIỆP HAI")){OpenMoment(1,false);return;}
                    y+=49;
                }else{
                    if(Command("HIỆP MỘT","36:30")){OpenMoment(2,false);return;}
                    if(Command("HIỆP HAI","72:42")){OpenMoment(1,false);return;}
                }
                if(Key(new Rect(x-4,y,width,42),"‹ THI ĐẤU"))momentChoices=confirmNew=false;
                return;
            }
            if(File.Exists(ResumeFile)&&Command("TIẾP TỤC TRẬN","11 V 11",true)){ResumePitch();return;}
            if(Command(confirmNew?"THAY TRẬN ĐÃ LƯU?":"ĐÁ GIAO HỮU","2 × 90 GIÂY",!File.Exists(ResumeFile))){NewFriendly();return;}
            float split=(width-7)*.5f;
            if(Key(new Rect(x-4,y,split,42),"KHOẢNH KHẮC",true)){momentChoices=true;confirmNew=false;return;}
            if(Key(new Rect(x+split+3,y,split,42),"ĐẤU NHÓM")){StartTraining(false);return;}
            y+=49;
            if(Command("LỊCH SỬ TRẬN","BÁO CÁO")){Reports();return;}
            if(!File.Exists(ResumeFile)&&Command("PHA BÓNG MẪU","SỐ 7")){OpenAttackDemo();return;}
        }else{
            var half=(width-7)*.5f;
            if(Key(new Rect(x-4,y,half,43),"SÚT PHẠT",true)){StartDuel(true);return;}
            if(Key(new Rect(x+half+3,y,half,43),"SÚT TỰ DO")){StartTraining(true);return;}
            y+=49;
            if(Key(new Rect(x-4,y,half,43),"Sân tập 11 v 11")){OpenPitch(true);return;}
            if(Key(new Rect(x+half+3,y,half,43),"Highlight")){OpenGallery();return;}
            y+=49;
            if(Key(new Rect(x-4,y,half,40),"Thử chiến thuật")){StartTrial(false);return;}
            if(Key(new Rect(x+half+3,y,half,40),"Thử hợp đồng")){StartTrial(true);return;}
            y+=46;
            var third=(width-10)/3;
            if(Key(new Rect(x-4,y,third,40),"Giữ bóng")){OpenPitch(false,"hold");return;}
            if(Key(new Rect(x+third+1,y,third,40),"Chạy chỗ")){OpenPitch(false,"run");return;}
            if(Key(new Rect(x+third*2+6,y,third,40),"Pha mẫu")){OpenAttackDemo();return;}
        }
    }
    void NewFriendly(){
        if(File.Exists(ResumeFile)&&!confirmNew){confirmNew=true;menuGroup=1;return;}
        OpenPitch(false);
    }
    void OpenDribble(bool defended=false){
        if(!Present(career) && File.Exists(SavePath))Resume();
        StartDuel(false,defended);
    }
    void StartTraining(bool free){
        if(free&&summary!=null)strikerIndex=squad.Length;
        SetShooting(free);Go(Page.Game);
    }
    void StartTrial(bool contract){
        commands.Clear();trialContract=contract;TrialRun();
    }
}
