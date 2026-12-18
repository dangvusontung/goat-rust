using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using UnityEngine;

public partial class VisionPitch : MonoBehaviour
{
    // First 18 floats of repr(C) Drill in ../vision_drill/drill.rs.
    [DllImport(DrillLibrary)] static extern IntPtr start();
    [DllImport(DrillLibrary)] static extern void finish(IntPtr state);
    [DllImport(DrillLibrary)] static extern void tick_physics(IntPtr state, float dt, float x, float z, float yaw, int pass);
    IntPtr state;
    readonly float[] data = new float[18];
    readonly Vector3[] memory = new Vector3[6];
    readonly float[] seen = new float[6];
    public Material surface;
    Camera cam;
    Transform ball;
    readonly Transform[] players = new Transform[7];
    readonly Transform[,] limbs = new Transform[7,4];
    readonly Dictionary<string,Material> mats = new Dictionary<string,Material>();
    const string Blue="147EEF", Red="F34029", Lime="BCFF58", White="F5FFF6", Navy="102337";
    float yaw, head, until;
    int vision=40;
    bool playing, pass, press;
    Vector2 move;
    string feedback="";
    float MemoryTime => .6f + (vision-40)*.068f;
    Vector3 Pos(int i) => new Vector3(data[i*2],0,data[i*2+1]);
    static Color Hue(string hex) { ColorUtility.TryParseHtmlString("#"+hex,out var color); return color; }

    Transform Shape(Transform parent,Vector3 pos,Vector3 scale,string hex, PrimitiveType type=PrimitiveType.Cube)
    {
        var obj=GameObject.CreatePrimitive(type);
        obj.transform.SetParent(parent,false);
        obj.transform.localPosition=pos;
        obj.transform.localScale=scale;
        if (obj.TryGetComponent<Collider>(out var collider)) collider.enabled=false;
        if(!mats.TryGetValue(hex,out var mat)){
            mat=new Material(surface){color=Hue(hex)};
            mat.SetFloat("_Glossiness",.06f);
            mats.Add(hex,mat);
        }
        obj.GetComponent<Renderer>().sharedMaterial=mat;
        return obj.transform;
    }
    Transform Group(string label,Transform parent,Vector3 pos)
    {
        var t=new GameObject(label).transform;
        t.SetParent(parent,false);
        t.localPosition=pos;
        return t;
    }
    void Arena()
    {
        cam=Group("First person",transform,Vector3.zero).gameObject.AddComponent<Camera>();
        cam.nearClipPlane=.09f;
        cam.farClipPlane=140;
        cam.fieldOfView=78;
        cam.clearFlags=CameraClearFlags.SolidColor;
        cam.backgroundColor=Hue("8FCEEB");
        var sun=Group("Sun",transform,Vector3.zero).gameObject.AddComponent<Light>();
        sun.type=LightType.Directional;
        sun.transform.rotation=Quaternion.Euler(52,-34,0);
        sun.intensity=.83f;
        sun.shadows=LightShadows.Hard;
        RenderSettings.ambientMode=UnityEngine.Rendering.AmbientMode.Flat;
        RenderSettings.ambientLight=Hue("858F99");
        RenderSettings.fog=true;
        RenderSettings.fogMode=FogMode.Linear;
        RenderSettings.fogStartDistance=25;
        RenderSettings.fogEndDistance=82;
        RenderSettings.fogColor=cam.backgroundColor;
        var pitch=smallPitch=Group("Training ground",transform,Vector3.zero);
        Shape(pitch,new Vector3(0,-.19f,0),new Vector3(130,.12f,130),"194433");
        for(int i=0;i<16;i++)
            Shape(pitch,new Vector3(0,-.055f,2*i-15),new Vector3(26,.1f,2),i%2==0?"185934":"1B673E");
        Shape(pitch,Vector3.zero,new Vector3(24,.012f,.085f),White);
        for(int i=0;i<60;i++){
            var r=Quaternion.Euler(0,6*i,0);
            Shape(pitch,r*Vector3.forward*3,new Vector3(.32f,.014f,.081f),White).rotation=r;
        }
        for(int side=0;side<4;side++){
            var rail=Group("Rail",pitch,Vector3.zero);
            rail.localRotation=Quaternion.Euler(0,90*side,0);
            int half=side%2==0?12:16, z=side%2==0?16:12;
            Shape(rail,new Vector3(0,0,z),new Vector3(half*2,.012f,.085f),White);
            Shape(rail,new Vector3(0,.45f,z+.5f),new Vector3(half*2+1,.9f,.23f),Navy);
            Shape(rail,new Vector3(0,.93f,z+.5f),new Vector3(half*2+1,.055f,.23f),Lime);
            for(int x=-half;x<=half;x+=4){
                Shape(rail,new Vector3(x,2,z+.52f),new Vector3(.09f,4,.09f),Navy);
                float height=5+Mathf.Abs(Mathf.Sin(x*9+side))*9;
                Shape(rail,new Vector3(x*2,height/2,z+17),new Vector3(7,height,6),x%8==0?"61859B":"54758C");
                Shape(rail,new Vector3(x,2,z+4),new Vector3(.6f,4,.6f),"6C5444");
                Shape(rail,new Vector3(x,4,z+4),new Vector3(4,5,4),"215C4F",PrimitiveType.Sphere);
            }
            for(int j=0;j<4;j++)
                Shape(rail,new Vector3(0,1.6f+.8f*j,z+.5f),new Vector3(half*2,.025f,.025f),Navy);
        }
    }
    readonly Transform[,] jointsOutfield=new Transform[6,4];
    Transform chest;
    void Athlete(int i){
        var body=players[i]=Group("Player "+i,transform,Pos(i));
        if(i==0){PosterPlayer(body);return;}
        string kit=i<3?Blue:Red,skin=new[]{"BA7854","AD654B","804132","D89166","774431","DBA378"}[i];
        Transform Round(Transform parent,float x,float y,float z,float w,float h,float d,string color){
            return Shape(parent,new Vector3(x,y,z),new Vector3(w,h*.5f,d),color,PrimitiveType.Capsule);
        }
        var trunk=Group("Spine",body,new Vector3(0,.93f,0));
        Round(body,0,.92f,0,.4f,.27f,.3f,Navy);
        Round(trunk,0,.21f,0,.418f,.63f,.278f,kit);
        Round(trunk,0,.37f,0,.47f,.43f,.31f,kit);
        Round(trunk,0,.54f,0,.19f,.22f,.19f,skin);
        Round(trunk,0,.51f,0,.24f,.08f,.235f,Navy);
        Round(trunk,0,.71f,.018f,.267f,.34f,.292f,skin);
        Shape(trunk,new Vector3(0,.783f,-.009f),new Vector3(.291f,.251f,.326f),"30252A",PrimitiveType.Sphere);
        Round(trunk,0,.72f,-.082f,.25f,.20f,.166f,"30252A");
        for(int j=0;j<2;j++){
            int side=j*2-1;
            Round(trunk,side*.135f,.695f,.014f,.042f,.075f,.044f,skin);
            var leg=limbs[i,j]=Group("Hip",body,new Vector3(side*.108f,.93f,0));
            Round(leg,0,-.255f,0,.17f,.49f,.193f,skin);
            Round(leg,0,-.10f,0,.219f,.398f,.26f,Navy);
            var knee=jointsOutfield[i,j]=Group("Knee",leg,new Vector3(0,-.435f,0));
            Round(knee,0,-.04f,0,.138f,.23f,.15f,skin);
            Round(knee,0,-.265f,0,.123f,.393f,.126f,White);
            Round(knee,0,-.185f,-.009f,.145f,.237f,.156f,White);
            Round(knee,0,-.117f,0,.146f,.048f,.15f,kit);
            Round(knee,0,-.434f,.064f,.154f,.135f,.313f,Navy);
            Round(knee,0,-.479f,.069f,.153f,.045f,.31f,Lime);
            var arm=limbs[i,j+2]=Group("Shoulder",trunk,new Vector3(side*.222f,.435f,0));
            Round(arm,0,-.17f,0,.124f,.37f,.139f,skin);
            Round(arm,0,-.055f,0,.175f,.291f,.184f,kit);
            Round(arm,0,-.149f,0,.159f,.043f,.17f,White);
            var elbow=jointsOutfield[i,j+2]=Group("Elbow",arm,new Vector3(0,-.292f,0));
            elbow.localRotation=Quaternion.Euler(-24,0,0);
            Round(elbow,0,-.117f,0,.11f,.329f,.117f,skin);
            Round(elbow,0,-.302f,0,.095f,.165f,.116f,skin);
        }
    }
    void Start(){SyncRefreshRate();Init();SetShooting(true);SelectLocation(1);}
    public void Init(){
        ResetDrill();
        Arena();
        for(int i=1;i<6;i++)Athlete(i);
        MakeFootball();
        DrawWorld(0);
    }
    void ResetDrill(){
        if(state!=IntPtr.Zero)finish(state);
        state=start();
        Marshal.Copy(state,data,0,18);
        for(int i=0;i<6;i++)seen[i]=-100;
        yaw=head=until=0;
        playing=false;
        Release();
    }
    void OnDestroy(){
#if UNITY_ANDROID && !UNITY_EDITOR
        if(writer!=null)EndVideo(false);
#endif
        if(state!=IntPtr.Zero)finish(state);
        state=IntPtr.Zero;
    }
    void OnApplicationPause(bool paused){
#if UNITY_ANDROID && !UNITY_EDITOR
        if(paused && writer!=null)EndVideo(false);
#endif
        ResetFrameStats();
        if(!paused)SyncRefreshRate();
        if(paused){if(momentMatch&&liveTap)PauseLiveTap();playing=false;Release();}
    }
    void OnApplicationQuit(){
        if(momentMatch&&liveTap)PauseLiveTap();
    }
    void Update(){
        if(page!=Page.Game){if(previousTick>0)ResetFrameStats();CareerUpdate();return;}
#if UNITY_ANDROID && !UNITY_EDITOR
        if(writer!=null){EncodeVideoFrame();return;}
#endif
        MeasureFrames();
        InputFrame();
#if UNITY_ANDROID && !UNITY_EDITOR
        if(writer!=null)return;
#endif
        if(page!=Page.Game)return;
        if(momentMatch){
            if(Input.GetKeyDown(KeyCode.Escape))ExitMoment();
            else try{TickMoment(Mathf.Min(.08f,Time.deltaTime));}
            catch(Exception e){ExitMoment();error=e.Message;Debug.LogException(e);}
            return;
        }
        if(duel){UpdateDuel(Mathf.Min(.08f,Time.deltaTime));return;}
        if(shooting){AdvanceShot(Mathf.Min(.08f,Time.deltaTime));return;}
        if(playing) Step(Mathf.Min(.05f,Time.deltaTime));
        else DrawWorld(0);
    }
    void Step(float dt){
        head=Mathf.Lerp(head,scan*151,dt*15);
        Vector3 dir=Quaternion.Euler(0,yaw,0)*new Vector3(move.x,0,move.y);
        if(press && data[14]!=0)dir=(Pos(6)-Pos(0)).normalized;
        float before=data[14];
        bool kicked=pass && before==0;
        int count=Mathf.Max(1,Mathf.CeilToInt(dt*90));
        for(int n=0;n<count;n++){
            tick_physics(state,dt/count,dir.x,dir.z,yaw*Mathf.Deg2Rad,pass?power:0);
            pass=false;
        }
        Marshal.Copy(state,data,0,18);
        var after=data[14];
        if(after!=0)charging=-1;
        if(after!=before && (before==0 || after==0)){
            feedback=after<0?(kicked?"PASS":"LOOSE BALL"):after>0?"BALL LOST":before>=3?"BALL WON":"FIRST TOUCH";
            until=data[17]+.75f;
#if UNITY_ANDROID && !UNITY_EDITOR
            using(var unity=new AndroidJavaClass("com.unity3d.player.UnityPlayer"))
            using(var activity=unity.GetStatic<AndroidJavaObject>("currentActivity"))
            activity.Call("runOnUiThread",new AndroidJavaRunnable(Haptic));
#endif
        }
        DrawWorld(dt);
    }
#if UNITY_ANDROID && !UNITY_EDITOR
    static void Haptic(){
        using(var unity=new AndroidJavaClass("com.unity3d.player.UnityPlayer"))
        using(var activity=unity.GetStatic<AndroidJavaObject>("currentActivity"))
        using(var window=activity.Call<AndroidJavaObject>("getWindow"))
        using(var view=window.Call<AndroidJavaObject>("getDecorView"))
            view.Call<bool>("performHapticFeedback",1);
    }
#endif
    void DrawWorld(float dt){
        cam.transform.SetPositionAndRotation(Pos(0)+Vector3.up*1.6f,Quaternion.Euler(25,yaw+head,0));
        var at=Pos(6)+Vector3.up*.12f;
        var delta=at-ball.position;
        if(dt>0 && delta.sqrMagnitude>0.0000001f)ball.Rotate(Vector3.Cross(Vector3.up,delta),delta.magnitude*480,Space.World);
        ball.position=at;
        for(int i=1;i<6;i++){
            var p=players[i];
            Vector3 travel=Pos(i)-p.position;
            p.position=Pos(i);
            var toward=travel.sqrMagnitude>.00001f?travel:Pos(6)-Pos(i);
            if(toward.sqrMagnitude>.00001f)p.rotation=Quaternion.Slerp(p.rotation,Quaternion.LookRotation(toward),dt==0?1:dt*10);
            float stride=Mathf.Sin(data[17]*10+i)*27*Mathf.Clamp01(travel.magnitude/(dt*3+.0001f));
            for(int j=0;j<4;j++)limbs[i,j].localRotation=Quaternion.Euler(j==0||j==3?stride:-stride,0,0);
            var uv=cam.WorldToViewportPoint(p.position+Vector3.up);
            if(uv.z>0 && uv.x>=0 && uv.x<=1 && uv.y>=0 && uv.y<=1){
                seen[i]=data[17];
                memory[i]=p.position;
            }
        }
    }
}
