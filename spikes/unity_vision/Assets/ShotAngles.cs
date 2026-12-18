using UnityEngine;

public partial class VisionPitch
{
    // X across the goal and perpendicular distance from its line, metres.
    static readonly Vector2[] starts={
        new Vector2(0,12), new Vector2(7,17), new Vector2(10,9),
        new Vector2(-10,9), new Vector2(-7,17), new Vector2(0,22)
    };
    static readonly Vector2[] targets={
        new Vector2(2.3f,1.35f),new Vector2(-5.55f,3.05f),new Vector2(-5.4f,2.15f),
        new Vector2(.5f,2.05f),new Vector2(.1f,2.65f),new Vector2(-4.5f,2.8f)
    };
    static readonly string[] locations={"CHÍNH DIỆN","CẮT TỪ PHẢI","GÓC HẸP PHẢI","GÓC HẸP TRÁI","LỆCH TRÁI","SÚT XA"};
    int location;
    Vector2 mapPress;
    float keeperBase;
    bool fullMap;
    float MapScale=>fullMap?1.1f:4.25f;
    Rect MapZoom=>new Rect(AngleMap.x,AngleMap.yMax-25,AngleMap.width,25);
    Rect AngleMap=>new Rect(HudLeft,223,186,163);
    Vector2 Pin(int i)=>new Vector2(AngleMap.center.x+starts[i].x*MapScale,AngleMap.y+14+starts[i].y*MapScale);
    Vector2 selectedPoint=starts[0];
    void PlacePoint(Vector2 point,int i){
        selectedPoint=point;location=i;
        spot=new Vector3(point.x,Radius,GoalZ-point.y);
        keeperBase=Mathf.Clamp(.85f*point.x/Mathf.Max(.85f,point.y),-2.85f,2.85f);
        if(freeKick)keeperBase+=point.x<0?1.55f:-1.55f;
        FaceTarget(0);
        Ready();
    }
    void FaceTarget(float targetX,float retreat=0){
        var offset=new Vector3(targetX-spot.x,0,GoalZ-spot.z);
        var facing=Quaternion.LookRotation(offset);
        cam.fieldOfView=41;
        var eye=spot-Vector3.up*Radius+facing*new Vector3(1.05f,2.2f+.15f*retreat,-5.4f-retreat);
        cam.transform.SetPositionAndRotation(eye,facing*Quaternion.Euler(6.5f,-Mathf.Atan2(1.05f,offset.magnitude+5.4f+retreat)*Mathf.Rad2Deg,0));
    }
    void SelectLocation(int i){
        PlacePoint(starts[i],i);
        // Start near the far post. Allow aiming beyond the frame to bend the ball back.
        aim=targets[i];
    }
    void ChoosePin(Vector2 p,bool snap){
        if(snap)mapPress=p;
        else if(location>=0 && (p-mapPress).sqrMagnitude<16)return;
        float best=7;
        int choice=-1;
        for(int i=0;i<starts.Length;i++){
            float d=(p-Pin(i)).magnitude;
            if(d<best){choice=i;best=d;}
        }
        if(!fullMap && snap && choice>=0){SelectLocation(choice);return;}
        float edge=fullMap?PitchSide:20;
        float x=Mathf.Clamp((p.x-AngleMap.center.x)/MapScale,-edge,edge);
        float depth=Mathf.Clamp((p.y-AngleMap.y-14)/MapScale,Radius,fullMap?PitchLength:28);
        PlacePoint(new Vector2(x,depth),-1);
    }
    void DrawAngles(){
        var r=AngleMap;
        Fill(r,HudInk);
        var rows=new Rect(r.x+3,r.y+3,r.width-6,r.height-30);
        Fill(rows,HudField);
        HudHalftone(rows,HudInk,.27f);
        var chalk=new Color(1,.95f,.8f,.74f);
        float cx=r.center.x, line=r.y+14;
        float wMap=fullMap?PitchSide*MapScale:r.width*.5f-6;
        Fill(new Rect(cx-wMap,line,wMap*2,1),chalk);
        if(fullMap){
            float hMap=PitchLength*MapScale;
            foreach(float s in new[]{-1f,1f})Fill(new Rect(cx+s*wMap,line,1,hMap),chalk);
            Fill(new Rect(cx-wMap,line+hMap,wMap*2,1),chalk);
            Fill(new Rect(cx-wMap,line+hMap*.5f,wMap*2,1),chalk);
        }
        Fill(new Rect(cx-Half*MapScale,line-5,2*Half*MapScale,5),HudCream);
        foreach(float depth in new[]{SixDepth,BoxDepth}){
            float w=(Half+depth)*MapScale,h=depth*MapScale;
            Fill(new Rect(cx-w,line,1,h),chalk);
            Fill(new Rect(cx+w,line,1,h),chalk);
            Fill(new Rect(cx-w,line+h,2*w+1,1),chalk);
        }
        var mark=new Vector2(cx,line+MarkDistance*MapScale);
        Spot(mark,3,chalk);
        for(int j=-32;j<=32;j++){
            float a=ArcLimit*j/32;
            Spot(mark+new Vector2(Mathf.Sin(a),Mathf.Cos(a))*ArcRadius*MapScale,1.6f,chalk);
        }
        if(!fullMap)for(int i=0;i<starts.Length;i++){
            if(i==location)Spot(Pin(i),25,HudGold);
            Spot(Pin(i),19,HudInk);
            Spot(Pin(i),12,i==location?HudGold:HudCream);
        }
        if(fullMap || (location<0 && selectedPoint.y<=28 && Mathf.Abs(selectedPoint.x)<=20))Sight(new Vector2(cx+selectedPoint.x*MapScale,line+selectedPoint.y*MapScale));
        Tag(MapZoom,(fullMap?"THU GỌN":"TOÀN SÂN")+"   "+selectedPoint.magnitude.ToString("0.0")+" m",false,12);
    }
}
