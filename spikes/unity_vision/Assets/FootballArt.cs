using UnityEngine;

public partial class VisionPitch
{
    // Icosahedron vertices point at the twelve pentagons of a truncated icosahedron.
    static Vector3[] PanelAxes(){
        var axes=new Vector3[12];
        axes[0]=Vector3.forward;axes[1]=Vector3.back;
        for(int i=0;i<5;i++){
            float a=i*2*Mathf.PI/5+Mathf.PI/2;
            axes[2+i]=new Vector3(2*Mathf.Cos(a),2*Mathf.Sin(a),1).normalized;
            axes[7+i]=-axes[2+i];
        }
        return axes;
    }
    static readonly Vector3[] axes=PanelAxes();
    static readonly Color leather=Hue("FFF4D6"),patchInk=Hue("062D36"),seam=Hue("49605A");
    static readonly Color ballRed=Hue("F24A27"),ballGold=Hue("FFBB37"),patchEdge=Hue("12605C");
    static Color Leather(Vector3 n,float aa){
        float a=-2,b=-2,c=-2,d=-2;
        foreach(var axis in axes){
            float v=Vector3.Dot(axis,n);
            if(v>a){d=c;c=b;b=a;a=v;}
            else if(v>b){d=c;c=b;b=v;}
            else if(v>c){d=c;c=v;}
            else if(v>d)d=v;
        }
        // The corner on AB lies along 2A+B. Divide both plane equations by
        // their normal lengths so all 90 seams have the same physical width.
        const float k=.4472135955f,ratio=(1+2*k)/(2+k);
        float pent=(b-ratio*a)*1.0505f;
        float hex=(c-d)*.58778525f;
        Color panel=leather;
        if(pent<0){
            panel=pent>-.033f?patchEdge:patchInk;
            // One pair of opposite maker's marks breaks the rotational symmetry.
            if(Mathf.Abs(n.z)>.93f && pent<-.045f){
                float slash=n.x-.61f*n.y;
                if(Mathf.Abs(n.y)<.17f && Mathf.Abs(slash+.043f)<.06f)panel=ballRed;
                else if(Mathf.Abs(n.y+.02f)<.114f && Mathf.Abs(slash-.075f)<.028f)panel=ballGold;
            }
        }
        float edge=pent<0?-pent:Mathf.Min(pent,hex);
        if(edge>.011f+aa)return panel;
        return Color.Lerp(seam,panel,(edge-.011f+aa)/(2*aa));
    }
    void MakeFootball(){
        const int w=512,h=256;
        var skin=new Texture2D(w,h,TextureFormat.RGBA32,true){
            wrapModeV=TextureWrapMode.Clamp,filterMode=FilterMode.Trilinear,mipMapBias=-.36f
        };
        var pixels=new Color32[w*h];
        for(int y=0;y<h;y++){
            float lat=((y+.5f)/h-.5f)*Mathf.PI;
            float ring=Mathf.Cos(lat),height=Mathf.Sin(lat);
            for(int x=0;x<w;x++){
                float u=(x+.5f)/w*2*Mathf.PI;
                pixels[y*w+x]=Leather(new Vector3(ring*Mathf.Sin(u),height,ring*Mathf.Cos(u)),Mathf.PI/w);
            }
        }
        skin.SetPixels32(pixels);skin.Apply(true,true);
        ball=Shape(transform,Vector3.zero,Vector3.one*Radius*2,White,PrimitiveType.Sphere);
        var kit=new Material(Resources.Load<Shader>("PosterBall")){mainTexture=skin};
        ball.GetComponent<Renderer>().sharedMaterial=kit;
    }
    static Texture2D DiscTexture(bool football){
        int n=football?384:96;
        var texture=new Texture2D(n,n,TextureFormat.RGBA32,true);
        var pixels=new Color32[n*n];
        var sun=new Vector3(-.48f,.74f,.45f).normalized;
        for(int y=0;y<n;y++)for(int x=0;x<n;x++){
            float u=(2*x+1f)/n-1,v=(2*y+1f)/n-1,r=u*u+v*v;
            if(r>=1)continue;
            Color ink=Color.white;
            if(football){
                var normal=new Vector3(u,v,Mathf.Sqrt(1-r));
                float lit=Vector3.Dot(sun,normal);
                float light=.76f+.14f*lit+.15f*Mathf.SmoothStep(0,1,(lit+.12f)*9);
                ink=Color.Lerp(patchInk,Leather(normal,1f/n)*light,Mathf.Clamp01((normal.z-.19f)*24));
                ink.a=Mathf.Clamp01((1-r)*n*.25f);
            }
            pixels[y*n+x]=ink;
        }
        texture.SetPixels32(pixels);texture.Apply(true,true);return texture;
    }
    // Right boot. Local y runs from the toe (0) down to the heel (1).
    static float BootWidth(float y){
        float w=1-.32f*Mathf.SmoothStep(0,1,(y-.36f)/.36f);
        if(y<.23f)w*=Mathf.Sqrt(Mathf.Max(0,1-Mathf.Pow(1-y/.23f,2)));
        if(y>.81f)w*=Mathf.Sqrt(Mathf.Max(0,1-Mathf.Pow((y-.81f)/.19f,2)));
        return w;
    }
    static float BootMid(float y)=>.47f+.075f*Mathf.SmoothStep(0,1,(y-.29f)/.39f);
    static int Zone(float x,float y){
        if(y<.21f)return 3;
        if(y>.755f)return 4;
        if(x<-.34f)return 1;
        if(x>.34f)return 2;
        return 0;
    }
    int BootHit(Vector2 p){
        float y=(p.y-Strike.y)/Strike.height;
        if(y<0||y>1)return -1;
        float x=(p.x-Strike.x)/Strike.width-BootMid(y);
        float half=.46f*BootWidth(y);
        if(Mathf.Abs(x)>half+.055f)return -1;
        return Zone(x/Mathf.Max(.01f,half),y);
    }
    static Texture2D[] BootArt(){
        const int w=240,h=440;
        var result=new Texture2D[6];
        var ink=HudInk;var trim=HudField;var active=HudGold;
        var leather=HudCream;var blue=Hue("5FBFA6");
        var pixels=new Color32[w*h];
        for(int selected=-1;selected<5;selected++){
            for(int j=0;j<h;j++){
                float y=(h-j-.5f)/h,half=.46f*BootWidth(y);
                for(int i=0;i<w;i++){
                    float x=((i+.5f)/w-BootMid(y))/half;
                    if(Mathf.Abs(x)>1)continue;
                    int zone=Zone(x,y);
                    var color=selected==zone?active:zone==0?trim:zone==3||zone==4?blue:leather;
                    color*=1-.18f*x*x;
                    bool border=Mathf.Abs(x)>.945f || y<.009f || y>.988f;
                    bool seam=Mathf.Abs(y-.21f)<.006f || Mathf.Abs(y-.755f)<.006f ||
                        (y>.21f && y<.755f && Mathf.Abs(Mathf.Abs(x)-.34f)<.022f);
                    if(border||seam)color=ink;
                    // Padded collar and recessed opening.
                    float collar=x*x*3.5f+Mathf.Pow((y-.755f)/.145f,2);
                    if(collar<1)color=collar<.64f?ink:trim;
                    if(y>.245f && y<.61f && Mathf.Abs(x)<.275f){
                        float t=Mathf.Repeat((y-.245f)*16,1);
                        if(Mathf.Abs(t-.5f-x*1.18f)<.09f||Mathf.Abs(t-.5f+x*1.18f)<.09f)
                            color=selected==0?ink:Color.white;
                    }
                    if(Mathf.Abs(x)>.47f && Mathf.Abs(x)<.81f && y>.31f && y<.5f &&
                       Mathf.Repeat((y-.31f)*17+x*.7f,1)<.35f)color=trim;
                    color.a=1;pixels[j*w+i]=color;
                }
            }
            var texture=new Texture2D(w,h,TextureFormat.RGBA32,true);
            texture.SetPixels32(pixels);texture.Apply(true,true);result[selected+1]=texture;
        }
        return result;
    }
}
