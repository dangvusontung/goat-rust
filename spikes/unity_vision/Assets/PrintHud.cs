using UnityEngine;

public partial class VisionPitch
{
    // Two-colour screen print. Cache the masks instead of repainting dots each frame.
    static readonly Color HudInk=Hue("062D31"),HudCream=Hue("FFF1CA"),
        HudGold=Hue("FFD451"),HudCoral=Hue("F65338"),HudField=Hue("11665C"),
        HudMint=Hue("9FDCC3"),HudShadow=new Color(.008f,.052f,.058f,.40f);
    Texture2D cutPaper,hudDots;
    float HudLeft=>Screen.safeArea.width>0?Mathf.Max(18,Screen.safeArea.xMin/Scale+5):18;
    float HudRight=>Screen.safeArea.width>0?W-Mathf.Max(18,(Screen.width-Screen.safeArea.xMax)/Scale+5):W-18;
    float HudCenter=>(HudLeft+HudRight)*.5f;
    Rect HudMenu=>new Rect(shooting?HudLeft+91:HudLeft+182,15,MenuButton.width,MenuButton.height);

    void InitPrintHud(){
        if(!marker)marker=DiscTexture(false);
        if(cutPaper)return;
        cutPaper=new Texture2D(128,48,TextureFormat.RGBA32,true);
        hudDots=new Texture2D(16,16,TextureFormat.RGBA32,true);
        var paper=new Color32[128*48];
        for(int y=0;y<48;y++)for(int x=0;x<128;x++){
            if(x+y<6||x+y>165)continue;
            paper[y*128+x]=Color.white;
        }
        cutPaper.wrapMode=TextureWrapMode.Clamp;
        cutPaper.SetPixels32(paper);cutPaper.Apply(true,true);
        var dots=new Color32[16*16];
        for(int y=0;y<16;y++)for(int x=0;x<16;x++){
            int a=x-4,b=y-4,c=x-12,d=y-12;
            if(a*a+b*b<6||c*c+d*d<6)dots[y*16+x]=Color.white;
        }
        hudDots.wrapMode=TextureWrapMode.Repeat;
        hudDots.SetPixels32(dots);hudDots.Apply(true,true);
    }
    void HudPaper(Rect rect,Color color){
        GUI.color=color;GUI.DrawTexture(rect,cutPaper);GUI.color=Color.white;
    }
    void HudHalftone(Rect rect,Color color,float alpha=.28f){
        color.a=alpha;GUI.color=color;
        GUI.DrawTextureWithTexCoords(rect,hudDots,new Rect(0,0,rect.width/8,rect.height/8));
        GUI.color=Color.white;
    }
    void HudType(Rect rect,string title,Color color,int size=13,TextAnchor anchor=TextAnchor.MiddleCenter){
        label.font=TitleFont;label.alignment=anchor;label.fontSize=size+2;label.normal.textColor=color;
        GUI.Label(rect,title,label);
    }
    void Tag(Rect rect,string title,bool on=false,int size=13){
        HudPaper(new Rect(rect.x+1,rect.y+2,rect.width,rect.height),HudShadow);
        HudPaper(rect,on?HudGold:HudInk);
        if(on)HudHalftone(new Rect(rect.x+2,rect.y+2,Mathf.Min(19,rect.width*.16f),rect.height-6),HudInk,.22f);
        HudType(rect,title,on?HudInk:HudCream,size);
    }
    void HudScore(Rect bar,string a,string b){
        HudPaper(bar,HudInk);
        var left=new Rect(bar.x,bar.y,bar.width*.5f-1,bar.height);
        var right=new Rect(left.xMax+2,bar.y,bar.width*.5f-1,bar.height);
        HudHalftone(new Rect(bar.x+3,bar.y+2,17,bar.height-6),HudMint,.26f);
        Fill(new Rect(bar.center.x-1,bar.y+9,2,bar.height-18),HudCoral);
        HudType(left,a,HudGold,13);HudType(right,b,HudCream,13);
    }
    void Sight(Vector2 p){
        Spot(p,17,HudInk);Spot(p,13,HudGold);Spot(p,6,HudCoral);
        for(int side=-1;side<=1;side+=2){
            Fill(new Rect(p.x-1,p.y+side*11-2,2,4),HudCream);
            Fill(new Rect(p.x+side*11-2,p.y-1,4,2),HudCream);
        }
    }
    static string MatchNotice(string id)=>id switch{
        "GOAL"=>"VÀO!", "SAVED"=>"CẢN PHÁ", "POST"=>"TRÚNG CỘT", "CROSSBAR"=>"TRÚNG XÀ",
        "BLOCK"=>"TRUNG VỆ CẢN PHÁ", "WALL"=>"TRÚNG HÀNG RÀO", "WIDE"=>"CHỆCH GÔN", "OVER"=>"VỌT XÀ", "SHORT"=>"THIẾU LỰC",
        "BALL LOST"=>"MẤT BÓNG", "BALL WON"=>"ĐOẠT BÓNG", "PASS"=>"CHUYỀN",
        "LOOSE BALL"=>"BÓNG TỰ DO", "FIRST TOUCH"=>"ĐỠ BÓNG", _=>id
    };
}
