using UnityEngine;

public partial class VisionPitch
{
    int charging=-1, power=50;
    float chargeStart;
    float Charge=>Mathf.Clamp01((data[17]-chargeStart)/.7f);
    int scan,walkId=-1,turnId=-1,scanId=-1,pressId=-1;
    float Scale=>Screen.height/400f;
    float W=>Screen.width/Scale;
    Vector2 Stick=>new Vector2(HudLeft+74,312);
    Rect Action=>new Rect(HudRight-97,267,88,88);
    Rect Left=>new Rect(HudRight-251,312,63,55);
    Rect Right=>new Rect(HudRight-180,312,63,55);
    Rect Play=>new Rect(HudRight-142,15,65,37);
    Rect ResetButton=>new Rect(HudRight-70,15,65,37);
    Rect Preset(int n)=>new Rect(HudLeft+60*n,15,54,37);
    void Release(){
        CancelFlick();exitTouch=-1;
        keeperFinger=bootFinger=shotFinger=-1;
        scrubFinger=-1;
        charging=walkId=turnId=scanId=pressId=-1;
        move=Vector2.zero;
        scan=0;head=0;press=pass=false;
    }
    void TouchPoint(int id, Vector2 pos,float dx, bool down,bool up){
        if(momentMatch){MomentTouch(id,new Vector2(pos.x/Scale,400-pos.y/Scale),down,up);return;}
        if(duel){DuelTouch(id,new Vector2(pos.x/Scale,400-pos.y/Scale),down,up);return;}
        if(down && !replaying && !flying && HudMenu.Contains(new Vector2(pos.x/Scale,400-pos.y/Scale))){Release();Go(Page.Menu);return;}
        Vector2 p=new Vector2(pos.x/Scale,400-pos.y/Scale);
        if(shooting){ShotInput(id,p,down,up);return;}
        if(down && ShotsTab.Contains(p)){SetShooting(true);return;}
        if(up){
            if(id==charging){power=Mathf.Max(1,Mathf.RoundToInt(100*Charge));pass=data[14]==0;charging=-1;}
            if(id==walkId){walkId=-1;move=Vector2.zero;}
            if(id==turnId)turnId=-1;
            if(id==scanId){scanId=-1;scan=0;}
            if(id==pressId){pressId=-1;press=false;}
            return;
        }
        if(down){
            for(int i=0;i<3;i++) if(Preset(i).Contains(p)){
                vision=40+i*25;ResetDrill();return;
            }
            if(ResetButton.Contains(p)){ResetDrill();return;}
            if(Play.Contains(p)){playing=!playing;Release();return;}
            playing=true;
            if(Action.Contains(p)){
                if(data[14]==0){charging=id;chargeStart=data[17];}
                else{press=true;pressId=id;}
            } else if(Left.Contains(p)||Right.Contains(p)){
                scanId=id;scan=Left.Contains(p)?-1:1;
            } else if(Vector2.Distance(p,Stick)<82)walkId=id;
            else turnId=id;
        }
        if(id==walkId)move=Vector2.ClampMagnitude(new Vector2(p.x-Stick.x,Stick.y-p.y)/44,1);
        if(id==turnId)yaw+=dx/Screen.width*285;
    }
    float lastMouse;
    void InputFrame(){
        for(int i=0;i<Input.touchCount;i++){
#if UNITY_ANDROID && !UNITY_EDITOR
            if(writer!=null)break;
#endif
            var t=Input.GetTouch(i);
            if(duel && t.phase==TouchPhase.Canceled){CancelFlick(t.fingerId);if(t.fingerId==exitTouch)exitTouch=-1;continue;}
            if(t.phase==TouchPhase.Canceled && t.fingerId==charging)charging=-1;
            if(t.phase==TouchPhase.Canceled && t.fingerId==keeperFinger)keeperFinger=-1;
            if(t.phase==TouchPhase.Canceled && t.fingerId==bootFinger)bootFinger=-1;
            TouchPoint(t.fingerId,t.position,t.deltaPosition.x,t.phase==TouchPhase.Began,t.phase==TouchPhase.Ended||t.phase==TouchPhase.Canceled);
        }
#if UNITY_EDITOR
        var mouse=Input.mousePosition;
        if(Input.GetMouseButton(0)||Input.GetMouseButtonUp(0))
            TouchPoint(100,mouse,mouse.x-lastMouse,Input.GetMouseButtonDown(0),Input.GetMouseButtonUp(0));
        lastMouse=mouse.x;
#endif
    }

    GUIStyle label;
    static void Fill(Rect rect,Color color){
        GUI.color=color;GUI.DrawTexture(rect,Texture2D.whiteTexture);GUI.color=Color.white;
    }
    Vector2 Map(Vector3 point)=>new Vector2(HudLeft+50+point.x*3.4f,127-point.z*3.4f);
    static Rect Center(Vector2 p,float size)=>new Rect(p.x-size/2,p.y-size/2,size,size);
    void OnGUI(){
        if(page!=Page.Game){CareerGUI();return;}
        if(Event.current.type!=EventType.Repaint || state==System.IntPtr.Zero)return;
        InitPrintHud();
        if(label==null)label=new GUIStyle(GUIStyle.none){alignment=TextAnchor.MiddleCenter,clipping=TextClipping.Clip};
        GUI.matrix=Matrix4x4.Scale(new Vector3(Scale,Scale,1));
        DrawFrameStats();
        if(momentMatch){MomentHud();return;}
        if(duel){DuelHud();return;}
        if(!replaying && !flying)Tag(HudMenu,"GOAT",false,12);
        if(shooting){ShotHud();return;}
        Tag(ShotsTab,"TẬP SÚT");
        for(int i=0;i<3;i++)Tag(Preset(i),"V "+(40+25*i),vision==40+25*i);
        Tag(Play,playing?"DỪNG":"CHƠI",playing);Tag(ResetButton,"ĐẶT LẠI",false,12);
        float wide=HudRight-HudLeft;
        float scoreX=wide>=622?Mathf.Clamp(HudCenter-83,HudLeft+252,HudRight-309):HudCenter-83;
        float scoreY=wide>=622?15:61;
        HudScore(new Rect(scoreX,scoreY,166,37),"XANH  "+data[15],"ĐỎ  "+data[16]);
        Tag(new Rect(scoreX+15,scoreY+39,136,24),"GHI NHỚ   "+MemoryTime.ToString("0.0")+" s",true,11);
        var pitch=new Rect(HudLeft+4,68,92,118);
        Fill(pitch,HudInk);
        Fill(new Rect(pitch.x+5,73,82,108),HudField);
        HudHalftone(new Rect(pitch.x+5,73,82,108),HudMint,.18f);
        Fill(new Rect(pitch.x+5,127,82,1),HudMint);
        for(int i=1;i<=5;i++){
            float age=data[17]-seen[i];
            if(age>=MemoryTime)continue;
            var color=i<3?HudCream:HudCoral;color.a=1-age/MemoryTime;
            Spot(Map(memory[i]),8,color);
        }
        var me=Map(Pos(0));
        Spot(me,10,HudGold);
        float theta=(yaw+head)*Mathf.Deg2Rad;
        var dir=new Vector2(Mathf.Sin(theta),-Mathf.Cos(theta));
        for(int i=4;i<14;i++)Fill(Center(me+dir*i,2),HudGold);
        Spot(Map(Pos(6)),6,HudInk);Spot(Map(Pos(6)),4,Color.white);
        Spot(Stick,110,HudShadow);
        for(int i=0;i<28;i++){
            var a=i*Mathf.PI/14;
            Spot(Stick+new Vector2(Mathf.Sin(a),Mathf.Cos(a))*47,3,HudCream);
        }
        var knob=Stick+new Vector2(move.x,-move.y)*36;
        Spot(knob,37,HudInk);Spot(knob,30,HudGold);
        Spot(Action.center,92,HudInk);Spot(Action.center,83,press?HudCoral:HudGold);
        HudType(Action,data[14]==0?"CHUYỀN":"ÁP SÁT",HudInk,15);
        if(charging>=0){
            Fill(new Rect(Action.x,Action.y-14,88,8),HudInk);
            Fill(new Rect(Action.x,Action.y-14,88*Charge,8),HudGold);
        }
        Tag(Left,"‹  TRÁI",scan<0);Tag(Right,"PHẢI  ›",scan>0);
        Spot(new Vector2(W/2,200),6,HudInk);Spot(new Vector2(W/2,200),4,HudCream);
        if(!playing)Tag(new Rect(HudCenter-143,231,286,51),"Kéo bên trái để chạy, vuốt để xoay\nGiữ CHUYỀN để tăng lực",false,13);
        else if(data[17]<until)Tag(new Rect(HudCenter-65,237,130,33),MatchNotice(feedback),true);
        var b=cam.WorldToViewportPoint(ball.position);
        if(b.y<0 && b.z>0 && b.x>=0 && b.x<=1){
            if(wide>630)Tag(new Rect(HudCenter-42,349,84,24),"BÓNG DƯỚI");
            else Tag(new Rect(HudCenter-42,282,84,24),"BÓNG DƯỚI");
        }else if(b.z<=0||b.x<0||b.x>1){
            var left=Vector3.Dot(ball.position-cam.transform.position,cam.transform.right)<0;
            Tag(new Rect(left?HudLeft+111:HudRight-82,153,76,29),left?"‹  BÓNG":"BÓNG  ›",true);
        }
    }
#if UNITY_EDITOR
    public void Capture(string output=null){
        LateUpdate();
        var target=new RenderTexture(1280,640,24);
        // Editor tests seek multiple poses in one frame. Bake each pose explicitly
        // so Unity cannot reuse the previous render’s skinning buffer.
        var poses=new System.Collections.Generic.List<(SkinnedMeshRenderer skin,GameObject preview,Mesh mesh)>();
        void Bake(Transform root){
            if(!root || !root.gameObject.activeInHierarchy || !root.TryGetComponent<SkinnedMeshRenderer>(out var skin))return;
            var mesh=new Mesh();skin.BakeMesh(mesh);skin.enabled=false;
            var preview=Group("Pose preview",root,Vector3.zero).gameObject;
            preview.layer=root.gameObject.layer;
            preview.AddComponent<MeshFilter>().sharedMesh=mesh;
            preview.AddComponent<MeshRenderer>().sharedMaterial=skin.sharedMaterial;
            poses.Add((skin,preview,mesh));
        }
        Bake(keeper);Bake(players[0]);
        if(hasMarker && markerBones!=null)Bake(markerBones[0]);
        if(freeKick && wallGroup)foreach(Transform player in wallGroup)Bake(player);
        try{cam.targetTexture=target;cam.Render();RenderTexture.active=target;}
        finally{foreach(var pose in poses){pose.skin.enabled=true;DestroyImmediate(pose.preview);DestroyImmediate(pose.mesh);}}
        var shot=new Texture2D(1280,640,TextureFormat.RGB24,false);
        shot.ReadPixels(new Rect(0,0,1280,640),0,0);shot.Apply();
        System.IO.File.WriteAllBytes(output ?? (shooting?"Build/Goal.png":"Build/Pitch.png"),output!=null && output.EndsWith(".jpg")?shot.EncodeToJPG(96):shot.EncodeToPNG());
        cam.targetTexture=null;RenderTexture.active=null;target.Release();DestroyImmediate(target);DestroyImmediate(shot);
    }
    public void SmokeTest(){
        if(data[14]!=0)throw new System.Exception("Opening possession");
        pass=true;Step(.016f);
        if(feedback!="PASS")throw new System.Exception("Pass");
        foreach(int side in new[]{-1,1}){
            scan=side;
            for(int i=0;i<30;i++)Step(.016f);
            if(head*side<145)throw new System.Exception("Scan");
        }
        ResetDrill();
        for(int i=0;i<180&&data[14]==0;i++)Step(.016f);
        if(feedback!="BALL LOST")throw new System.Exception("Turnover");
        foreach(int v in new[]{40,65,90}) {
            vision=v; ResetDrill();DrawWorld(0);
            if(seen[1]<0 || seen[2]<0)throw new System.Exception("No opening teammates");
            scan=1; for(int n=0;n<80;n++)Step(.016f);
            if((data[17]-seen[1]<MemoryTime)!=(v>40))throw new System.Exception("Vision memory");
        }
        ResetDrill();move=Vector2.up;Step(.03f);
        if(data[1]<=-7)throw new System.Exception("Movement");
    }
#endif
}
