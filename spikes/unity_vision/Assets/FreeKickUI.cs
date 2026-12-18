using System.IO;
using UnityEngine;

public partial class VisionPitch {
    bool freeKick,galleryOpen;
    int freeSpot,highlightStatus,galleryOffset;
    string[] galleryFiles;
    static readonly Vector2[] freeSpots={new Vector2(0,22),new Vector2(-8,20),new Vector2(8,20),new Vector2(0,28)};
    static readonly string[] freeLabels={"22 M · GIỮA","22 M · TRÁI","22 M · PHẢI","28 M · GIỮA"};
    Rect FreeSpotTab=>new Rect(HudLeft,64,133,38);
    Rect SaveTab=>new Rect(HudRight-145,duel?58:68,145,39);
    bool SaveTap(Vector2 p){
        if(outcome=="" || flying)return false;
#if UNITY_ANDROID && !UNITY_EDITOR
        if(VideoTab.Contains(p)){StartVideo();return true;}
#endif
        if(viewingHighlight || !SaveTab.Contains(p))return false;
        if(highlightStatus!=1)highlightStatus=SaveHighlight()?1:-1;
        return true;
    }
    void DrawSave(){
#if UNITY_ANDROID && !UNITY_EDITOR
        Tag(VideoTab,exportView==view?"ĐÃ LƯU MP4":videoLabel,exportView!=view,13);
#endif
        if(viewingHighlight)return;
        Tag(SaveTab,highlightStatus==1?"ĐÃ LƯU":highlightStatus<0?"LỖI · THỬ LẠI":"LƯU HIGHLIGHT",highlightStatus!=1,13);
    }
    void OpenGallery(){
        galleryFiles=HighlightFiles();galleryOpen=true;galleryOffset=0;
    }
    void Gallery(float x,float y,float w){
        if(galleryFiles.Length==0)Type(new Rect(x,y,w,44),"Chưa có highlight",16,Parchment);
        for(int i=0;i<3 && galleryOffset+i<galleryFiles.Length;i++){
            var file=galleryFiles[galleryOffset+i];
            var title=File.GetLastWriteTime(file).ToString("dd/MM/yyyy   ·   HH:mm:ss");
            if(Key(new Rect(x,y+i*50,w,44),"▶    "+title)){
                if(!LoadHighlight(file))error="Không đọc được highlight";
                return;
            }
        }
        float third=(w-12)/3;
        y+=152;
        if(Key(new Rect(x,y,third,39),"‹  Về")){galleryOpen=false;error="";}
        if(galleryOffset>0 && Key(new Rect(x+third+6,y,third,39),"Mới hơn"))galleryOffset-=3;
        if(galleryOffset+3<galleryFiles.Length && Key(new Rect(x+2*third+12,y,third,39),"Cũ hơn"))galleryOffset+=3;
    }
}
