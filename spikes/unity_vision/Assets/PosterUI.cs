using UnityEngine;
using System;
using System.IO;

public partial class VisionPitch {
    const string Parchment="FFF1CA",Petrol="062D31",Gold="FFD451",Vermilion="F65338",Jade="11665C";
    Font displayTypeface,bodyTypeface,strongTypeface;
    Font TitleFont=>displayTypeface?displayTypeface:displayTypeface=Resources.Load<Font>("BarlowCondensed-Bold");
    Font BodyFont=>bodyTypeface?bodyTypeface:bodyTypeface=Resources.Load<Font>("Barlow-Medium");
    Font StrongFace=>strongTypeface?strongTypeface:strongTypeface=Resources.Load<Font>("Barlow-Bold");
    Texture2D cover,wordmark,slant,screenDots;
    readonly Texture2D[] tabArt=new Texture2D[7];
    GUIStyle plain,button,entry,printStyle;
    float rowY,panelWidth,contentHeight=320,scrollLeft;
    bool draggingList;
    Vector2 downAt;
    void InitPrint(){
        if(plain!=null)return;
        InitPrintHud();
        if(label==null)label=new GUIStyle(GUIStyle.none){alignment=TextAnchor.MiddleCenter,clipping=TextClipping.Clip};
        cover=Resources.Load<Texture2D>("Entrance");
        wordmark=Resources.Load<Texture2D>("GoatMark");
        slant=Resources.Load<Texture2D>("Slant");
        var icons=new[]{"money","player","train","match","table","legacy","world"};
        for(int i=0;i<icons.Length;i++)tabArt[i]=Resources.Load<Texture2D>("tab_"+icons[i]);
        screenDots=new Texture2D(16,16,TextureFormat.RGBA32,false);
        screenDots.wrapMode=TextureWrapMode.Repeat;
        for(int y=0;y<16;y++)for(int x=0;x<16;x++){
            float a=(x-3)*(x-3)+(y-3)*(y-3),b=(x-11)*(x-11)+(y-11)*(y-11);
            screenDots.SetPixel(x,y,new Color(1,1,1,Mathf.Clamp01(3-Mathf.Sqrt(Mathf.Min(a,b)))));
        }
        screenDots.Apply();
        plain=new GUIStyle(GUIStyle.none){alignment=TextAnchor.MiddleLeft,wordWrap=true,font=BodyFont};
        printStyle=new GUIStyle(GUIStyle.none){clipping=TextClipping.Clip};
        button=new GUIStyle(GUIStyle.none){alignment=TextAnchor.MiddleCenter,fontSize=16,font=StrongFace,wordWrap=true};
        entry=new GUIStyle(GUI.skin.textField){fontSize=18,font=BodyFont,alignment=TextAnchor.MiddleLeft,padding=new RectOffset(12,10,0,0)};
        foreach(var st in new[]{entry.normal,entry.hover,entry.active,entry.focused}){
            st.background=null;st.textColor=Hue(Petrol);
        }
    }
    void Dots(Rect r,string color,float opacity,float pitch=6){
        var c=Hue(color);c.a=opacity;GUI.color=c;
        GUI.DrawTextureWithTexCoords(r,screenDots,new Rect(0,0,r.width/pitch,r.height/pitch));
        GUI.color=Color.white;
    }
    void Slash(Rect r,string color){
        GUI.color=Hue(color);GUI.DrawTexture(r,slant);GUI.color=Color.white;
    }
    void Type(Rect r,string title,int size,string color,TextAnchor align=TextAnchor.MiddleLeft,Font font=null){
        printStyle.font=font?font:TitleFont;printStyle.alignment=align;printStyle.fontSize=size;
        printStyle.normal.textColor=Hue(color);
        var value=new GUIContent(title);
        float length=printStyle.CalcSize(value).x;
        if(length>r.width)printStyle.fontSize=Mathf.Max(10,Mathf.FloorToInt(size*r.width/length));
        GUI.Label(r,value,printStyle);
    }
    Rect Row(float height=36){
        var r=new Rect(0,rowY,panelWidth,height);rowY+=height+5;return r;
    }
    void TextAt(Rect r,string text,int size=15,string color="FFF3CE",bool bold=false){
        plain.fontSize=size;plain.font=bold?StrongFace:BodyFont;plain.normal.textColor=Hue(color);
        plain.fontStyle=FontStyle.Normal;GUI.Label(r,text,plain);
    }
    bool Hit(Rect r)=>GUI.Button(r,GUIContent.none,GUIStyle.none)&&!draggingList;
    bool Key(Rect r,string title,bool highlight=false){
        var pressed=GUIUtility.hotControl!=0&&r.Contains(Event.current.mousePosition)&&!draggingList;
        string bg=pressed?Vermilion:highlight?Gold:"12554F";
        Fill(r,Hue(bg));
        Fill(new Rect(r.x,r.y,r.width,1),Hue(highlight?Parchment:"287268"));
        if(highlight)Slash(new Rect(r.xMax-14,r.yMax-8,14,8),Vermilion);
        button.fontSize=16;
        var content=new GUIContent(title);
        while(button.fontSize>11&&button.CalcHeight(content,r.width-12)>r.height-2)button.fontSize--;
        button.normal.textColor=button.hover.textColor=button.active.textColor=Hue(highlight&&!pressed?Petrol:Parchment);
        var inner=r;inner.x+=6;inner.width-=12;
        GUI.Label(inner,content,button);
        return Hit(r);
    }
    bool ActionRow(string title,bool highlight=false){
        button.fontSize=16;
        return Key(Row(Mathf.Max(37,button.CalcHeight(new GUIContent(title),panelWidth-24)+12)),title,highlight);
    }
    void Info(string value,bool strong=false){
        if(string.IsNullOrWhiteSpace(value))return;
        plain.fontSize=strong?19:15;plain.font=strong?StrongFace:BodyFont;
        var r=Row(Mathf.Max(29,plain.CalcHeight(new GUIContent(value),panelWidth-24)+11));
        Fill(r,Hue(strong?"124841":"0B383A"));
        if(strong)Fill(new Rect(r.x,r.y,4,r.height),Hue(Vermilion));
        r.x+=12;r.width-=24;
        TextAt(r,value,strong?19:15,strong?Gold:Parchment,strong);
    }
    void Section(string kicker,string title){
        var r=Row(56);
        Type(new Rect(0,r.y,r.width,16),kicker.ToUpperInvariant(),12,Gold,TextAnchor.MiddleLeft,StrongFace);
        Type(new Rect(0,r.y+14,r.width-42,36),title.ToUpperInvariant(),29,Parchment);
        for(int i=0;i<3;i++)Slash(new Rect(r.xMax-36+i*11,r.y+22,11,21),i==0?Vermilion:Gold);
        Fill(new Rect(0,r.yMax-1,r.width,1),Hue("34645A"));
    }
    void MetricRow(string label1,string val1,string label2,string val2,string label3,string val3){
        var r=Row(58);r.width=(r.width-10)/3;
        void Cell(string key,string val,int i){
            Fill(r,Hue(i==0?Gold:"113F40"));
            Type(new Rect(r.x+10,r.y+3,r.width-18,18),key.ToUpperInvariant(),12,i==0?Petrol:"A7D5BC",TextAnchor.MiddleLeft,StrongFace);
            Type(new Rect(r.x+10,r.y+18,r.width-18,37),val,26,i==0?Petrol:Parchment);
            r.x+=r.width+5;
        }
        Cell(label1,val1,0);Cell(label2,val2,1);Cell(label3,val3,2);
    }
    void Meter(string label,int value,int max){
        var r=Row(30);
        float w=Mathf.Min(180,panelWidth*.4f);
        Type(new Rect(0,r.y,w-6,30),label,15,Parchment,TextAnchor.MiddleLeft,BodyFont);
        var line=new Rect(w,r.y+11,panelWidth-w-68,8);
        Fill(line,Hue("205354"));line.width*=Mathf.Clamp01(value/(float)Mathf.Max(1,max));Fill(line,Hue(Gold));
        Type(new Rect(panelWidth-65,r.y,65,30),value+" / "+max,16,Parchment,TextAnchor.MiddleRight);
    }
    string InputLine(string value){
        var r=Row(40);Fill(r,Hue(Parchment));return GUI.TextField(r,value,32,entry);
    }
    int Pair(string left,string right){
        var r=Row(39);r.width=(r.width-6)*.5f;
        if(Key(r,left,true))return 0;
        r.x+=r.width+6;return Key(r,right)?1:-1;
    }
    void CareerUpdate(){
        if(Input.touchCount>0){
            var t=Input.GetTouch(0);
            if(t.phase==TouchPhase.Began){downAt=t.position;draggingList=false;}
            if(!passingGesture&&t.phase==TouchPhase.Moved&&downAt.x/Scale>scrollLeft&&page!=Page.Menu){
                if(Mathf.Abs(t.position.y-downAt.y)>6*Scale)draggingList=true;
                if(draggingList)scroll.y=Mathf.Clamp(scroll.y+t.deltaPosition.y/Scale,0,Mathf.Max(0,contentHeight-320));
            }
        }else draggingList=false;
        if(Input.GetKeyDown(KeyCode.Escape))BackCareer();
        if(page==Page.Pitch)TickPitch();
        if(page==Page.Trial)TickTrial();
    }
    void BackCareer(){
        if(page==Page.Nation||page==Page.Role||page==Page.Club)Go(Page.Create);
        else if(page==Page.Report&&batch!=null)Go(Page.Pitch);
        else if(page==Page.Report&&report!=null)Reports();
        else if(page!=Page.Menu)Go(Page.Menu);
    }
    void CareerGUI(){
        InitPrint();
        GUI.matrix=Matrix4x4.Scale(new Vector3(Scale,Scale,1));
        var safe=Screen.safeArea;
        float left=Mathf.Max(14,safe.xMin/Scale+6),right=Mathf.Min(W-14,safe.xMax/Scale-6);
        Fill(new Rect(0,0,W,400),Hue("05292D"));
        try{
            if(page==Page.Menu)Entrance(left,right);
            else CareerFrame(left,right);
        }catch(Exception e){if(error!=e.Message)Debug.LogException(e);error=e.Message;}
        if(error!=""){
            var r=new Rect(left,345,right-left,44);Fill(r,Hue("A73322"));
            Type(new Rect(left+10,345,r.width-48,44),error,15,Parchment,TextAnchor.MiddleLeft,StrongFace);
            if(Key(new Rect(right-39,347,37,40),"×"))error="";
        }
    }
    void CareerFrame(float left,float right){
        bool hub=page>=Page.Home&&page<=Page.Country&&!Present(beat);
        float side=Mathf.Clamp((right-left)*.21f,125,175);
        float x=left+side+14;
        Fill(new Rect(0,0,x-10,400),Hue("061F25"));
        Dots(new Rect(0,0,x-10,400),Jade,.27f);
        GUI.DrawTexture(new Rect(left,8,Mathf.Min(side,120),40),wordmark,ScaleMode.ScaleToFit);
        if(hub){
            for(int i=0;i<tabs.Length;i++){
                var dest=(Page)((int)Page.Home+i);
                var r=new Rect(left,55+i*40,side,36);
                bool active=page==dest;
                if(active)Slash(r,Gold);
                else Fill(new Rect(r.x+5,r.yMax,r.width-12,1),Hue("174245"));
                GUI.DrawTexture(new Rect(left+10,r.y+6,24,24),tabArt[i],ScaleMode.ScaleToFit);
                Type(new Rect(left+39,r.y,side-50,36),tabs[i].ToUpperInvariant(),18,active?Petrol:Parchment);
                if(Hit(r))Go(dest);
            }
        }else{
            var r=new Rect(left,57,side,233);
            GUI.DrawTexture(r,cover,ScaleMode.ScaleAndCrop);
            Fill(new Rect(left,290,side,3),Hue(Gold));
            Type(new Rect(left,294,side,34),"GOAT   /   01",16,Parchment);
        }
        if(Key(new Rect(left,342,side,38),"‹   "+(page==Page.Club||page==Page.Nation||page==Page.Role||page==Page.Report?"Trở về":"Menu")))BackCareer();
        float w=right-x;
        var head=new Rect(x,0,w,46);
        bool hasPlayer=Present(career)&&(hub||page==Page.Season||page==Page.Retired||Present(beat));
        string heading=hasPlayer?$"{career["player_name"]}   /   {career["club_name"]}":page switch {
            Page.Pitch=>attackDemo?"PHẢN CÔNG   /   78′":"SÂN CỎ   /   11 V 11",Page.Report=>"PHÒNG PHÂN TÍCH",Page.Trial=>"THỬ SỨC",_=>"SỰ NGHIỆP MỚI"};
        Type(new Rect(x,2,w*.65f,42),heading,20,Parchment);
        Type(new Rect(x+w*.66f,2,w*.34f,42),hasPlayer?(string)career["calendar_week_label"]:"GOAT   /   FOOTBALL",14,Gold,TextAnchor.MiddleRight,StrongFace);
        Fill(new Rect(head.x,45,w,2),Hue(Vermilion));
        panelWidth=w-12;scrollLeft=x;
        var before=page;
        scroll=GUI.BeginScrollView(new Rect(x,55,w,320),scroll,new Rect(0,0,panelWidth,contentHeight),false,false,GUIStyle.none,GUIStyle.none);
        rowY=0;
        try{DrawPage();}
        finally{
            GUI.EndScrollView();
            contentHeight=before==page?Mathf.Max(320,rowY+4):320;
        }
        if(contentHeight>320){
            Fill(new Rect(right-4,55,3,320),Hue("145453"));
            Fill(new Rect(right-4,55+scroll.y*320/contentHeight,3,320*320/contentHeight),Hue(Gold));
        }
    }
}
