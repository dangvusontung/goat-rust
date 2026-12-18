using System.Collections.Generic;
using UnityEngine;

public partial class VisionPitch
{
    // Each terrace uses its own local frame. Positive depth is away from play.
    void PosterStands(Transform turf)
    {
        var points=new List<Vector3>(60000);
        var dyes=new List<Color32>(60000);
        var indices=new List<int>(100000);
        var seed=new System.Random(1968);
        float Rand()=> (float)seed.NextDouble();
        Color32 Pigment(int rgb)=>new Color32((byte)(rgb>>16),(byte)(rgb>>8),(byte)rgb,255);
        var ink=Pigment(0x062D36);
        var dark=Pigment(0x0A4045);
        var sea=Pigment(0x106260);
        var jade=Pigment(0x27847B);
        var cream=Pigment(0xFFE9AD);
        var gold=Pigment(0xF8B83D);
        var red=Pigment(0xE25A37);
        var shirts=new[]{dark,sea,jade,sea,cream,dark,ink,gold,sea,ink};
        Vector3 origin=default,across=default,outward=default;
        Vector3 At(float x,float y,float depth)=>origin+x*across+y*Vector3.up+depth*outward;
        void Vertex(Vector3 p,Color32 color){points.Add(p);dyes.Add(color);}
        void Face(int n){
            int start=points.Count-n;
            for(int i=2;i<n;i++){
                indices.Add(start);indices.Add(start+i-1);indices.Add(start+i);
            }
        }
        void Panel(float left,float right,float bottom,float top,float depth,Color32 color,float shear=0){
            Vertex(At(left,bottom,depth),color);Vertex(At(right,bottom,depth),color);
            Vertex(At(right+shear,top,depth),color);Vertex(At(left+shear,top,depth),color);
            Face(4);
        }
        void Fan(float x,float y,float d){
            float h=y+.4f+.25f*Rand(),w=.21f+.10f*Rand();
            var kit=shirts[seed.Next(shirts.Length)];
            if(Rand()<.21f){
                float lean=Rand()<.5f?-.24f:.24f;
                Panel(x-.055f,x+.055f,h-.19f,h+.31f,d+.02f,kit,lean);
                Panel(x-.057f+lean,x+.057f+lean,h+.3f,h+.42f,d+.02f,cream);
            }
            Vertex(At(x-w,y,d),kit);Vertex(At(x+w,y,d),kit);
            Vertex(At(x+w*.67f,h-.035f,d),kit);Vertex(At(x-w*.63f,h,d),kit);
            Face(4);
            x+=.11f*(Rand()-.5f);
            var face=Rand()<.58f?cream:Rand()<.5f?gold:jade;
            for(int k=0;k<6;k++){
                float a=k*Mathf.PI/3;
                Vertex(At(x+.128f*Mathf.Cos(a),h+.092f+.155f*Mathf.Sin(a),d-.018f),k==1||k==2?ink:face);
            }
            Face(6);
        }
        void Canopy(float left,float right){
            // The front lip and triangular rafters sit below a single pitched sheet.
            Vertex(At(left,6.2f,5.8f),ink);Vertex(At(right,6.2f,5.8f),ink);
            Vertex(At(right,7.64f,.6f),dark);Vertex(At(left,7.64f,.6f),dark);Face(4);
            Panel(left,right,7.33f,7.72f,.6f,ink);
            Panel(left,right,7.66f,7.76f,.56f,cream);
            int bays=Mathf.CeilToInt((right-left)/5);
            for(int b=0;b<bays;b++){
                float x=left+b*(right-left)/bays;
                Panel(x,x+.22f,3.9f,6.25f,5.7f,ink);
                Vertex(At(x,6.1f,5.72f),sea);Vertex(At(x,7.59f,.59f),sea);
                Vertex(At(x,7.22f,.59f),ink);Face(3);
                Panel(x,x+1.15f,7.37f,7.62f,.55f,b%3==0?gold:jade,.7f);
            }
        }
        void Floodlights(float x){
            Panel(x-.16f,x+.16f,3,10.65f,5.9f,ink);
            Panel(x-.16f,x-.1f,5,10.65f,5.85f,cream);
            Panel(x-1.65f,x+1.65f,10,11.78f,5.8f,ink);
            Panel(x-1.55f,x+1.55f,10.1f,11.68f,5.73f,sea);
            for(int j=-3;j<=3;j++)for(int k=0;k<3;k++){
                for(int i=0;i<8;i++){
                    float a=(i+.5f)*Mathf.PI/4;
                    Vertex(At(x+.43f*j+.21f*Mathf.Cos(a),10.42f+.47f*k+.21f*Mathf.Sin(a),5.65f),
                        new Color32(255,252,219,255));
                }
                Face(8);
            }
        }
        void Terrace(Vector3 direction,float half,float depth,bool end){
            outward=direction;across=Vector3.Cross(Vector3.up,direction);
            origin=new Vector3(0,0,-PitchLength/2)+direction*depth;
            // Extend the back rows into the corners to close the bowl.
            for(int row=0;row<8;row++){
                float d=.6f+row*.69f,y=.84f+.48f*row,l=half+d;
                Panel(-l-.35f,l+.35f,y-.57f,y+.31f,d+.32f,row%2==0?ink:dark);
                Vertex(At(-l+.37f,y-.23f,d-.37f),ink);Vertex(At(l-.37f,y-.23f,d-.37f),ink);
                Vertex(At(l+.32f,y-.23f,d+.32f),ink);Vertex(At(-l-.32f,y-.23f,d+.32f),ink);Face(4);
                int seats=Mathf.FloorToInt(2*l/.72f);
                for(int i=0;i<seats;i++){
                    float x=l*((2*i+1f)/seats-1)+.12f*(Rand()-.5f);
                    if(Mathf.Abs(Mathf.Repeat(x,12)-6)<.7f)continue;
                    Fan(x,y,d);
                }
            }
            Panel(-half,half,-.18f,1.08f,0,ink);
            Panel(-half,half,.11f,.17f,-.025f,sea);
            Panel(-half,half,1.03f,1.09f,-.025f,cream);
            // Screen-printed scallops and diagonal bands on the barrier.
            for(float x=-half+3;x<half;x+=6){
                if(Mathf.Abs(x)<9)continue;
                for(int i=0;i<9;i++){
                    float a=Mathf.PI*i/8;
                    Vertex(At(x+1.46f*Mathf.Cos(a),1.01f-.62f*Mathf.Sin(a),-.04f),i%2==0?gold:red);
                }
                Face(9);
                for(int i=0;i<3;i++){
                    float bx=x-2.95f+i*.32f;
                    Panel(bx,bx+.17f,.24f,.91f,-.04f,i==0?cream:jade,.42f);
                }
            }
            if(end){
                Canopy(-half,-19);Canopy(19,half);
                Floodlights(-14);Floodlights(14);
            }else Canopy(-half,half);
        }
        Terrace(Vector3.forward,42,PitchLength/2+9,true);
        Terrace(Vector3.back,42,PitchLength/2+9,true);
        Terrace(Vector3.left,PitchLength/2+9,42,false);
        Terrace(Vector3.right,PitchLength/2+9,42,false);
        var obj=Group("Printed terraces",turf,Vector3.zero).gameObject;
        var mesh=new Mesh{name="Terraces and floodlights"};
        if(points.Count>65535)mesh.indexFormat=UnityEngine.Rendering.IndexFormat.UInt32;
        mesh.SetVertices(points);mesh.SetColors(dyes);mesh.SetTriangles(indices,0);
        mesh.UploadMeshData(true);
        obj.AddComponent<MeshFilter>().sharedMesh=mesh;
        var renderer=obj.AddComponent<MeshRenderer>();
        renderer.sharedMaterial=new Material(Resources.Load<Shader>("Stands"));
        renderer.shadowCastingMode=UnityEngine.Rendering.ShadowCastingMode.Off;
        renderer.receiveShadows=false;
    }
}
